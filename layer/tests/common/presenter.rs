//! The application under observation: presents frames to a headless swapchain.

use super::{PresenterOpts, LAYER_NAME, LIBRARY};
use ash::{ext, khr, vk};
use std::time::Duration;

/// An instance on which the layer has been confirmed active.
pub struct App {
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    pub physical_device: vk::PhysicalDevice,
}

impl App {
    pub fn new() -> Self {
        unsafe {
            // Rust ignores SIGPIPE; most Vulkan applications do not.
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);

            let entry = ash::Entry::load().unwrap();
            let layers = entry.enumerate_instance_layer_properties().unwrap();
            assert!(
                layers
                    .iter()
                    .any(|l| l.layer_name_as_c_str().unwrap().to_bytes() == LAYER_NAME.as_bytes()),
                "the loader did not find {LAYER_NAME}"
            );

            let app_info = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let extensions = [
                khr::surface::NAME.as_ptr(),
                ext::headless_surface::NAME.as_ptr(),
            ];
            let instance = entry
                .create_instance(
                    &vk::InstanceCreateInfo::default()
                        .application_info(&app_info)
                        .enabled_extension_names(&extensions),
                    None,
                )
                .unwrap();
            assert!(layer_is_mapped(), "the loader did not load {LIBRARY}");

            let physical_device = instance.enumerate_physical_devices().unwrap()[0];
            App {
                entry,
                instance,
                physical_device,
            }
        }
    }

    pub fn create_device(&self, extensions: &[*const i8]) -> ash::Device {
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&[1.0])];
        unsafe {
            self.instance
                .create_device(
                    self.physical_device,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .enabled_extension_names(extensions),
                    None,
                )
                .unwrap()
        }
    }

    /// Shut down, checking that the layer outlives the instance.
    ///
    /// The loader unloads layers here, but the layer's writer thread can still
    /// be running if the disk stalled. Unmapping its code would crash the
    /// application, so the library must stay put.
    pub fn destroy(self) {
        unsafe { self.instance.destroy_instance(None) };
        assert!(layer_is_mapped(), "{LIBRARY} was unloaded");
    }
}

fn layer_is_mapped() -> bool {
    std::fs::read_to_string("/proc/self/maps")
        .unwrap()
        .contains(LIBRARY)
}

/// File name of the library containing `function`.
///
/// Being mapped is not enough to prove the layer is active: the loader maps a
/// library before finding out that it is not a usable layer.
fn library_of(function: *const libc::c_void) -> String {
    unsafe {
        let mut info: libc::Dl_info = std::mem::zeroed();
        assert_ne!(libc::dladdr(function, &mut info), 0);
        let path = std::ffi::CStr::from_ptr(info.dli_fname).to_str().unwrap();
        path.rsplit('/').next().unwrap().to_string()
    }
}

pub fn run(opts: &PresenterOpts) {
    let app = App::new();
    let headless = ext::headless_surface::Instance::new(&app.entry, &app.instance);
    let surfaces = khr::surface::Instance::new(&app.entry, &app.instance);
    unsafe {
        let surface = headless
            .create_headless_surface(&vk::HeadlessSurfaceCreateInfoEXT::default(), None)
            .unwrap();
        assert!(surfaces
            .get_physical_device_surface_support(app.physical_device, 0, surface)
            .unwrap());
        let format = surfaces
            .get_physical_device_surface_formats(app.physical_device, surface)
            .unwrap()[0];
        let capabilities = surfaces
            .get_physical_device_surface_capabilities(app.physical_device, surface)
            .unwrap();
        let swapchain_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(capabilities.min_image_count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(vk::Extent2D {
                width: 64,
                height: 64,
            })
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .pre_transform(capabilities.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(vk::PresentModeKHR::FIFO);

        for _ in 0..opts.devices {
            let device = app.create_device(&[khr::swapchain::NAME.as_ptr()]);
            for _ in 0..opts.swapchains {
                present_frames(&app, &device, &swapchain_info, opts);
            }
            device.destroy_device(None);
        }
        surfaces.destroy_surface(surface, None);
    }
    app.destroy();
    println!("presented {}", opts.frames * opts.swapchains * opts.devices);
}

unsafe fn present_frames(
    app: &App,
    device: &ash::Device,
    swapchain_info: &vk::SwapchainCreateInfoKHR,
    opts: &PresenterOpts,
) {
    let swapchains = khr::swapchain::Device::new(&app.instance, device);
    assert_eq!(
        library_of(swapchains.fp().queue_present_khr as *const libc::c_void),
        LIBRARY,
        "present calls do not go through the layer"
    );
    let swapchain = swapchains.create_swapchain(swapchain_info, None).unwrap();
    let images = swapchains.get_swapchain_images(swapchain).unwrap();
    let queue = device.get_device_queue(0, 0);
    let pool = device
        .create_command_pool(&vk::CommandPoolCreateInfo::default(), None)
        .unwrap();
    let fence = device
        .create_fence(&vk::FenceCreateInfo::default(), None)
        .unwrap();
    let wait = || {
        device.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        device.reset_fences(&[fence]).unwrap();
    };

    // One command buffer per image, making it presentable.
    let commands = device
        .allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .command_buffer_count(images.len() as u32),
        )
        .unwrap();
    for (&command, &image) in commands.iter().zip(&images) {
        device
            .begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())
            .unwrap();
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        device.cmd_pipeline_barrier(
            command,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::BOTTOM_OF_PIPE,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
        device.end_command_buffer(command).unwrap();
    }

    for frame in 0..opts.frames {
        let (index, _) = swapchains
            .acquire_next_image(swapchain, u64::MAX, vk::Semaphore::null(), fence)
            .unwrap();
        wait();
        let command = [commands[index as usize]];
        let submit = vk::SubmitInfo::default().command_buffers(&command);
        device.queue_submit(queue, &[submit], fence).unwrap();
        wait();
        if opts.pause_at == Some(frame) {
            std::thread::sleep(Duration::from_millis(50));
        }
        swapchains
            .queue_present(
                queue,
                &vk::PresentInfoKHR::default()
                    .swapchains(&[swapchain])
                    .image_indices(&[index]),
            )
            .unwrap();
    }

    if opts.kill_self {
        // Long enough for the layer's once-a-second flush.
        std::thread::sleep(Duration::from_millis(1500));
        libc::raise(libc::SIGKILL);
    }

    device.device_wait_idle().unwrap();
    device.destroy_fence(fence, None);
    device.destroy_command_pool(pool, None);
    swapchains.destroy_swapchain(swapchain, None);
}
