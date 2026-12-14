//! Vulkan layer that logs when an application presents each frame.
//!
//! See `docs/superpowers/specs/2026-12-14-vulkan-layer-design.md`.
//!
//! The loader puts this library between the application and the driver. It finds
//! us through one exported symbol, after which every call arrives through the
//! function pointers we hand out from the two `GetProcAddr` functions. Anything
//! we do not name there goes straight to the next layer.

pub mod dispatch;
pub mod loader;
pub mod recorder;

use ash::vk;
use dispatch::{key, typed, DeviceData, InstanceData, Swapchains, DEVICES, INSTANCES};
use recorder::{DeviceInfo, Frame, Recorder};
use std::ffi::{c_char, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;

/// The only symbol the loader looks up by name.
///
/// # Safety
/// Called by the Vulkan loader with a valid structure.
#[no_mangle]
pub unsafe extern "system" fn vkNegotiateLoaderLayerInterfaceVersion(
    interface: *mut loader::NegotiateLayerInterface,
) -> vk::Result {
    let Some(interface) = interface.as_mut() else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    if interface.loader_layer_interface_version < loader::INTERFACE_VERSION {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    interface.loader_layer_interface_version = loader::INTERFACE_VERSION;
    interface.get_instance_proc_addr = Some(get_instance_proc_addr);
    interface.get_device_proc_addr = Some(get_device_proc_addr);
    interface.get_physical_device_proc_addr = None;
    vk::Result::SUCCESS
}

/// Erase a function's type, as `GetProcAddr` returns it.
macro_rules! untyped {
    ($function:path as $signature:ty) => {
        Some(std::mem::transmute::<$signature, unsafe extern "system" fn()>($function))
    };
}

/// Our replacement for a device-level function, if we have one.
unsafe fn device_intercept(name: &CStr) -> vk::PFN_vkVoidFunction {
    match name.to_bytes() {
        b"vkGetDeviceProcAddr" => untyped!(get_device_proc_addr as vk::PFN_vkGetDeviceProcAddr),
        b"vkDestroyDevice" => untyped!(destroy_device as vk::PFN_vkDestroyDevice),
        b"vkCreateSwapchainKHR" => untyped!(create_swapchain as vk::PFN_vkCreateSwapchainKHR),
        b"vkCreateSharedSwapchainsKHR" => {
            untyped!(create_shared_swapchains as vk::PFN_vkCreateSharedSwapchainsKHR)
        }
        b"vkQueuePresentKHR" => untyped!(queue_present as vk::PFN_vkQueuePresentKHR),
        _ => None,
    }
}

/// Our replacement for an instance-level function, if we have one.
unsafe fn instance_intercept(name: &CStr) -> vk::PFN_vkVoidFunction {
    match name.to_bytes() {
        b"vkGetInstanceProcAddr" => {
            untyped!(get_instance_proc_addr as vk::PFN_vkGetInstanceProcAddr)
        }
        b"vkCreateInstance" => untyped!(create_instance as vk::PFN_vkCreateInstance),
        b"vkDestroyInstance" => untyped!(destroy_instance as vk::PFN_vkDestroyInstance),
        b"vkCreateDevice" => untyped!(create_device as vk::PFN_vkCreateDevice),
        _ => None,
    }
}

unsafe extern "system" fn get_instance_proc_addr(
    instance: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let c_name = CStr::from_ptr(name);
    if let Some(ours) = instance_intercept(c_name) {
        return Some(ours);
    }
    if instance == vk::Instance::null() {
        return None;
    }
    let data = INSTANCES.get(key(instance))?;
    // Ask below first: a function the driver does not offer must stay absent.
    let next = (data.get_instance_proc_addr)(instance, name)?;
    device_intercept(c_name).or(Some(next))
}

unsafe extern "system" fn get_device_proc_addr(
    device: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    if device == vk::Device::null() {
        return None;
    }
    let data = DEVICES.get(key(device))?;
    let next = (data.get_device_proc_addr)(device, name)?;
    device_intercept(CStr::from_ptr(name)).or(Some(next))
}

unsafe extern "system" fn create_instance(
    create_info: *const vk::InstanceCreateInfo,
    allocator: *const vk::AllocationCallbacks,
    instance: *mut vk::Instance,
) -> vk::Result {
    let Some(link) = loader::take_instance_link((*create_info).p_next) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let next = link.get_instance_proc_addr;
    let Some(create) =
        typed::<vk::PFN_vkCreateInstance>(next(vk::Instance::null(), c"vkCreateInstance".as_ptr()))
    else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };

    let result = create(create_info, allocator, instance);
    if result != vk::Result::SUCCESS {
        return result;
    }

    let instance = *instance;
    let (Some(destroy_instance), Some(get_physical_device_properties)) = (
        typed(next(instance, c"vkDestroyInstance".as_ptr())),
        typed(next(instance, c"vkGetPhysicalDeviceProperties".as_ptr())),
    ) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    INSTANCES.insert(
        key(instance),
        InstanceData {
            instance,
            get_instance_proc_addr: next,
            destroy_instance,
            get_physical_device_properties,
        },
    );
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_instance(
    instance: vk::Instance,
    allocator: *const vk::AllocationCallbacks,
) {
    if instance == vk::Instance::null() {
        return;
    }
    // Removed first: once destroyed, the loader may reuse the key.
    if let Some(data) = INSTANCES.remove(key(instance)) {
        (data.destroy_instance)(instance, allocator);
    }
}

unsafe extern "system" fn create_device(
    physical_device: vk::PhysicalDevice,
    create_info: *const vk::DeviceCreateInfo,
    allocator: *const vk::AllocationCallbacks,
    device: *mut vk::Device,
) -> vk::Result {
    let Some(instance) = INSTANCES.get(key(physical_device)) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let Some(link) = loader::take_device_link((*create_info).p_next) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    let next = link.get_device_proc_addr;
    let Some(create) = typed::<vk::PFN_vkCreateDevice>((link.get_instance_proc_addr)(
        instance.instance,
        c"vkCreateDevice".as_ptr(),
    )) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };

    let result = create(physical_device, create_info, allocator, device);
    if result != vk::Result::SUCCESS {
        return result;
    }

    let device = *device;
    let Some(destroy_device) = typed(next(device, c"vkDestroyDevice".as_ptr())) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    DEVICES.insert(
        key(device),
        DeviceData {
            get_device_proc_addr: next,
            destroy_device,
            queue_present: typed(next(device, c"vkQueuePresentKHR".as_ptr())),
            create_swapchain: typed(next(device, c"vkCreateSwapchainKHR".as_ptr())),
            create_shared_swapchains: typed(next(device, c"vkCreateSharedSwapchainsKHR".as_ptr())),
            swapchains: Swapchains::default(),
            recorder: never_unwind(|| start_recorder(&instance, physical_device)).flatten(),
        },
    );
    vk::Result::SUCCESS
}

unsafe extern "system" fn destroy_device(
    device: vk::Device,
    allocator: *const vk::AllocationCallbacks,
) {
    if device == vk::Device::null() {
        return;
    }
    if let Some(data) = DEVICES.remove(key(device)) {
        let next = data.destroy_device;
        // Vulkan forbids using a device while it is being destroyed, so this is
        // the last reference. If an application breaks that rule, the recorder
        // closes the log by itself when the other call lets go.
        if let Some(recorder) = Arc::into_inner(data).and_then(|data| data.recorder) {
            never_unwind(|| recorder.finish());
        }
        next(device, allocator);
    }
}

unsafe extern "system" fn create_swapchain(
    device: vk::Device,
    create_info: *const vk::SwapchainCreateInfoKHR,
    allocator: *const vk::AllocationCallbacks,
    swapchain: *mut vk::SwapchainKHR,
) -> vk::Result {
    let Some(data) = DEVICES.get(key(device)) else {
        return vk::Result::ERROR_UNKNOWN;
    };
    let Some(next) = data.create_swapchain else {
        return vk::Result::ERROR_UNKNOWN;
    };
    let result = next(device, create_info, allocator, swapchain);
    if result == vk::Result::SUCCESS {
        never_unwind(|| data.swapchains.created(*swapchain));
    }
    result
}

unsafe extern "system" fn create_shared_swapchains(
    device: vk::Device,
    count: u32,
    create_infos: *const vk::SwapchainCreateInfoKHR,
    allocator: *const vk::AllocationCallbacks,
    swapchains: *mut vk::SwapchainKHR,
) -> vk::Result {
    let Some(data) = DEVICES.get(key(device)) else {
        return vk::Result::ERROR_UNKNOWN;
    };
    let Some(next) = data.create_shared_swapchains else {
        return vk::Result::ERROR_UNKNOWN;
    };
    let result = next(device, count, create_infos, allocator, swapchains);
    if result == vk::Result::SUCCESS {
        never_unwind(|| {
            for i in 0..count as usize {
                data.swapchains.created(*swapchains.add(i));
            }
        });
    }
    result
}

unsafe extern "system" fn queue_present(
    queue: vk::Queue,
    present_info: *const vk::PresentInfoKHR,
) -> vk::Result {
    let t_ns = recorder::now_ns();
    let data = DEVICES.get(key(queue));
    if let Some(data) = &data {
        never_unwind(|| record_present(data, present_info, t_ns));
    }
    match data.as_ref().and_then(|d| d.queue_present) {
        Some(next) => next(queue, present_info),
        // Unreachable: this function is only handed out for devices that have
        // a `queue_present` to call.
        None => vk::Result::ERROR_UNKNOWN,
    }
}

/// Start recording a new device, if the user asked for it. Any failure leaves
/// the application running without a log.
unsafe fn start_recorder(
    instance: &InstanceData,
    physical_device: vk::PhysicalDevice,
) -> Option<Recorder> {
    let dir = std::env::var_os("PARALLAX_LAYER_DIR").filter(|dir| !dir.is_empty())?;
    let dir = PathBuf::from(dir);

    let mut properties = vk::PhysicalDeviceProperties::default();
    (instance.get_physical_device_properties)(physical_device, &mut properties);
    let device = properties.device_name_as_c_str().unwrap_or(c"unknown");
    let process = std::fs::read("/proc/self/comm").unwrap_or_default();
    let info = DeviceInfo {
        process: String::from_utf8_lossy(&process).trim_end().to_string(),
        pid: std::process::id(),
        device: device.to_string_lossy().into_owned(),
        driver_version: properties.driver_version,
    };
    // Silent on failure: this is the application's thread, where writing to a
    // closed stderr could kill it. See `Recorder::start`.
    Recorder::start(&dir, info).ok()
}

unsafe fn record_present(data: &DeviceData, present_info: *const vk::PresentInfoKHR, t_ns: u64) {
    let (Some(recorder), Some(info)) = (&data.recorder, present_info.as_ref()) else {
        return;
    };
    for i in 0..info.swapchain_count as usize {
        recorder.offer(Frame {
            swapchain: data.swapchains.number(*info.p_swapchains.add(i)),
            t_ns,
        });
    }
}

/// Run our own bookkeeping so that a bug in it cannot take the host down: a
/// panic crossing into C aborts the process. Calls to the next layer stay
/// outside, so they always happen.
fn never_unwind<T>(body: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(body)).ok()
}

/// The hooks against a fake driver, for what lavapipe cannot be made to do.
#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    unsafe extern "system" fn no_function(
        _: vk::Device,
        _: *const c_char,
    ) -> vk::PFN_vkVoidFunction {
        None
    }
    unsafe extern "system" fn destroy(_: vk::Device, _: *const vk::AllocationCallbacks) {}
    unsafe extern "system" fn out_of_date(
        _: vk::Queue,
        _: *const vk::PresentInfoKHR,
    ) -> vk::Result {
        vk::Result::ERROR_OUT_OF_DATE_KHR
    }
    unsafe extern "system" fn two_swapchains(
        _: vk::Device,
        _: u32,
        _: *const vk::SwapchainCreateInfoKHR,
        _: *const vk::AllocationCallbacks,
        out: *mut vk::SwapchainKHR,
    ) -> vk::Result {
        *out = vk::SwapchainKHR::from_raw(70);
        *out.add(1) = vk::SwapchainKHR::from_raw(80);
        vk::Result::SUCCESS
    }

    /// Register a device whose dispatch key is the address of `word`.
    fn fake_device(word: &mut usize, recorder: Option<Recorder>) -> u64 {
        *word = word as *mut usize as usize;
        DEVICES.insert(
            *word,
            DeviceData {
                get_device_proc_addr: no_function,
                destroy_device: destroy,
                queue_present: Some(out_of_date),
                create_swapchain: None,
                create_shared_swapchains: Some(two_swapchains),
                swapchains: Swapchains::default(),
                recorder,
            },
        );
        *word as u64
    }

    /// Hiding OUT_OF_DATE would stop applications from handling a resize.
    #[test]
    fn present_result_reaches_the_application() {
        let mut word = 0;
        let handle = fake_device(&mut word, None);
        let result =
            unsafe { queue_present(vk::Queue::from_raw(handle), &vk::PresentInfoKHR::default()) };
        assert_eq!(result, vk::Result::ERROR_OUT_OF_DATE_KHR);
        unsafe { destroy_device(vk::Device::from_raw(handle), std::ptr::null()) };
    }

    #[test]
    fn every_swapchain_in_a_present_is_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let info = DeviceInfo {
            process: "fake".into(),
            pid: 1,
            device: "fake".into(),
            driver_version: 1,
        };
        let recorder = Recorder::start(dir.path(), info).unwrap();
        let mut word = 0;
        let handle = fake_device(&mut word, Some(recorder));

        let mut swapchains = [vk::SwapchainKHR::null(); 2];
        unsafe {
            let device = vk::Device::from_raw(handle);
            let null = std::ptr::null();
            let out = swapchains.as_mut_ptr();
            let created = create_shared_swapchains(device, 2, std::ptr::null(), null, out);
            assert_eq!(created, vk::Result::SUCCESS);
            let present = vk::PresentInfoKHR::default()
                .swapchains(&swapchains)
                .image_indices(&[0, 0]);
            let _ = queue_present(vk::Queue::from_raw(handle), &present);
            destroy_device(device, null);
        }

        let log = std::fs::read_to_string(dir.path().join("fake-1-0.jsonl")).unwrap();
        for swapchain in ["\"swapchain\":1,", "\"swapchain\":2,"] {
            assert_eq!(log.matches(swapchain).count(), 1, "{log}");
        }
    }

    #[test]
    fn panics_do_not_escape_our_bookkeeping() {
        assert_eq!(never_unwind(|| panic!("a bug in the layer")), None::<()>);
        assert_eq!(never_unwind(|| 1), Some(1));
    }
}
