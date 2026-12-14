//! What lies below this layer, for each live instance and device.

use crate::recorder::Recorder;
use ash::vk::{self, Handle};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

pub static INSTANCES: LazyLock<Table<InstanceData>> = LazyLock::new(Table::default);
pub static DEVICES: LazyLock<Table<DeviceData>> = LazyLock::new(Table::default);

pub struct InstanceData {
    pub instance: vk::Instance,
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pub destroy_instance: vk::PFN_vkDestroyInstance,
    pub get_physical_device_properties: vk::PFN_vkGetPhysicalDeviceProperties,
}

pub struct DeviceData {
    pub get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr,
    pub destroy_device: vk::PFN_vkDestroyDevice,
    /// Absent unless the application enabled VK_KHR_swapchain.
    pub queue_present: Option<vk::PFN_vkQueuePresentKHR>,
    pub recorder: Option<Recorder>,
}

/// Identifies the instance or device a dispatchable handle belongs to.
///
/// The first word of every dispatchable object is a pointer the loader stored
/// there. An instance shares its value with its physical devices, and a device
/// with its queues and command buffers.
///
/// # Safety
/// `handle` must be a live, non-null dispatchable handle.
pub unsafe fn key(handle: impl Handle) -> usize {
    *(handle.as_raw() as *const usize)
}

/// Reinterpret an untyped function pointer as the type its name implies.
///
/// # Safety
/// `F` must be the function-pointer type of the function that was looked up.
pub unsafe fn typed<F: Copy>(function: vk::PFN_vkVoidFunction) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<unsafe extern "system" fn()>()) };
    function.map(|f| std::mem::transmute_copy(&f))
}

/// Entries are handed out as `Arc`s so that no lock is held while calling down:
/// present can block for a whole refresh interval.
pub struct Table<T>(RwLock<HashMap<usize, Arc<T>>>);

impl<T> Default for Table<T> {
    fn default() -> Self {
        Table(RwLock::default())
    }
}

// A poisoned lock is still usable: every operation is a single map call, so a
// panic cannot have left an entry half-written.
impl<T> Table<T> {
    pub fn get(&self, key: usize) -> Option<Arc<T>> {
        let map = self.0.read().unwrap_or_else(PoisonError::into_inner);
        map.get(&key).cloned()
    }

    pub fn insert(&self, key: usize, value: T) {
        let mut map = self.0.write().unwrap_or_else(PoisonError::into_inner);
        map.insert(key, Arc::new(value));
    }

    pub fn remove(&self, key: usize) -> Option<Arc<T>> {
        let mut map = self.0.write().unwrap_or_else(PoisonError::into_inner);
        map.remove(&key)
    }
}
