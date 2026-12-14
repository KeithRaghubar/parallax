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
use dispatch::{key, typed, DeviceData, InstanceData, DEVICES, INSTANCES};
use std::ffi::{c_char, CStr};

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
    let Some(destroy_instance) = typed(next(instance, c"vkDestroyInstance".as_ptr())) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };
    INSTANCES.insert(
        key(instance),
        InstanceData {
            instance,
            get_instance_proc_addr: next,
            destroy_instance,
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
            recorder: None,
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
        (data.destroy_device)(device, allocator);
    }
}

unsafe extern "system" fn queue_present(
    queue: vk::Queue,
    present_info: *const vk::PresentInfoKHR,
) -> vk::Result {
    let data = DEVICES.get(key(queue));
    match data.as_ref().and_then(|d| d.queue_present) {
        Some(next) => next(queue, present_info),
        // Unreachable: this function is only handed out for devices that have
        // a `queue_present` to call.
        None => vk::Result::ERROR_UNKNOWN,
    }
}
