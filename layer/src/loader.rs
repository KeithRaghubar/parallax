//! The private interface between the Vulkan loader and its layers.
//!
//! Hand-written from `vulkan/vk_layer.h`, which `ash` does not cover. The
//! loader and every layer below share these structs, so layout is ABI.

use ash::vk;
use std::ffi::c_void;

/// The interface version this layer speaks: negotiated entry points.
pub const INTERFACE_VERSION: u32 = 2;

/// `VkLayerFunction::VK_LAYER_LINK_INFO`
const LAYER_LINK_INFO: i32 = 0;

/// `VkNegotiateLayerInterface`
#[repr(C)]
pub struct NegotiateLayerInterface {
    pub s_type: i32,
    pub p_next: *mut c_void,
    pub loader_layer_interface_version: u32,
    pub get_instance_proc_addr: Option<vk::PFN_vkGetInstanceProcAddr>,
    pub get_device_proc_addr: Option<vk::PFN_vkGetDeviceProcAddr>,
    pub get_physical_device_proc_addr: Option<vk::PFN_vkGetInstanceProcAddr>,
}

/// `VkLayerInstanceLink`
#[repr(C)]
pub struct InstanceLink {
    next: *mut InstanceLink,
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    get_physical_device_proc_addr: Option<vk::PFN_vkGetInstanceProcAddr>,
}

/// `VkLayerDeviceLink`
#[repr(C)]
pub struct DeviceLink {
    next: *mut DeviceLink,
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pub get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr,
}

/// `VkLayerInstanceCreateInfo` and `VkLayerDeviceCreateInfo`.
///
/// `link` is a union in C, holding a link only when `function` says so. This
/// struct is only ever viewed through the loader's pointer, never created, so
/// the union's other, larger members do not need declaring.
#[repr(C)]
struct LayerCreateInfo<Link> {
    s_type: vk::StructureType,
    p_next: *const c_void,
    function: i32,
    link: *mut Link,
}

/// A link in the loader's singly linked list of layers.
trait Link: Sized {
    const CREATE_INFO: vk::StructureType;
    fn next(&self) -> *mut Self;
}

impl Link for InstanceLink {
    const CREATE_INFO: vk::StructureType = vk::StructureType::LOADER_INSTANCE_CREATE_INFO;
    fn next(&self) -> *mut Self {
        self.next
    }
}

impl Link for DeviceLink {
    const CREATE_INFO: vk::StructureType = vk::StructureType::LOADER_DEVICE_CREATE_INFO;
    fn next(&self) -> *mut Self {
        self.next
    }
}

/// Take this layer's link out of an instance create-info chain.
///
/// # Safety
/// `p_next` must be the `pNext` of a create-info passed down by the loader.
pub unsafe fn take_instance_link<'a>(p_next: *const c_void) -> Option<&'a InstanceLink> {
    take_link(p_next)
}

/// Take this layer's link out of a device create-info chain.
///
/// # Safety
/// `p_next` must be the `pNext` of a create-info passed down by the loader.
pub unsafe fn take_device_link<'a>(p_next: *const c_void) -> Option<&'a DeviceLink> {
    take_link(p_next)
}

/// Find the link, and advance the chain so the next layer finds its own.
unsafe fn take_link<'a, L: Link>(mut p_next: *const c_void) -> Option<&'a L> {
    while !p_next.is_null() {
        let base = p_next.cast::<vk::BaseInStructure>();
        if (*base).s_type == L::CREATE_INFO {
            // The same structure type also carries loader callbacks, told apart
            // by `function`. Writing through it is the documented protocol.
            let info = p_next.cast::<LayerCreateInfo<L>>().cast_mut();
            if (*info).function == LAYER_LINK_INFO {
                let link = (*info).link.as_ref()?;
                (*info).link = link.next();
                return Some(link);
            }
        }
        p_next = (*base).p_next.cast();
    }
    None
}
