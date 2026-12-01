use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use libloading::Library;

use crate::{CoreError, Result};

// Verified against NVIDIA/nvapi (nvapi_interface.h)
const ID_NVAPI_INITIALIZE: u32 = 0x0150_e828;
const ID_NVAPI_DRS_CREATE_SESSION: u32 = 0x0694_d52e;
const ID_NVAPI_DRS_DESTROY_SESSION: u32 = 0xdad9_cff8;
const ID_NVAPI_DRS_LOAD_SETTINGS: u32 = 0x375d_bd6b;
const ID_NVAPI_DRS_SAVE_SETTINGS: u32 = 0xfcbc_7e14;
const ID_NVAPI_DRS_SET_SETTING: u32 = 0x577d_d202;
const ID_NVAPI_DRS_GET_SETTING: u32 = 0x73bf_8338;
const ID_NVAPI_DRS_DELETE_PROFILE_SETTING: u32 = 0xe4a2_6362;
const ID_NVAPI_DRS_GET_BASE_PROFILE: u32 = 0xda84_66a0;

// Verified against NVIDIA/nvapi (nvapi_lite_common.h)
const NVAPI_OK: i32 = 0;
const NVAPI_SETTING_NOT_FOUND: i32 = -160;
const NVAPI_UNICODE_STRING_MAX: usize = 2048;
const NVAPI_BINARY_DATA_MAX: usize = 4096;
const NVDRS_DWORD_TYPE: i32 = 0;

// Verified against NVIDIA/nvapi (nvapi.h, _NVDRS_SETTING_V1 under #pragma pack(push, 4))
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct NvDrsBinarySetting {
    value_length: u32,
    value_data: [u8; NVAPI_BINARY_DATA_MAX],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
union NvDrsSettingValue {
    u32_value: u32,
    binary_value: NvDrsBinarySetting,
    wsz_value: [u16; NVAPI_UNICODE_STRING_MAX],
    u64_value: u64,
    f32_value: f32,
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct NvDrsSetting {
    version: u32,
    setting_name: [u16; NVAPI_UNICODE_STRING_MAX],
    setting_id: u32,
    setting_type: i32,
    setting_location: i32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: NvDrsSettingValue,
    current: NvDrsSettingValue,
}

const NVDRS_SETTING_VER1: u32 = (size_of::<NvDrsSetting>() as u32) | (1u32 << 16);

type QueryInterfaceFn = unsafe extern "C" fn(id: u32) -> *const c_void;
type NvInitializeFn = unsafe extern "C" fn() -> i32;
type DrsCreateSessionFn = unsafe extern "C" fn(*mut *mut c_void) -> i32;
type DrsDestroySessionFn = unsafe extern "C" fn(*mut c_void) -> i32;
type DrsLoadSettingsFn = unsafe extern "C" fn(*mut c_void) -> i32;
type DrsSaveSettingsFn = unsafe extern "C" fn(*mut c_void) -> i32;
type DrsGetBaseProfileFn = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;
type DrsGetSettingFn = unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut NvDrsSetting) -> i32;
type DrsSetSettingFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut NvDrsSetting) -> i32;
type DrsDeleteSettingFn = unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> i32;

struct NvApi {
    _lib: Library,
    drs_create_session: DrsCreateSessionFn,
    drs_destroy_session: DrsDestroySessionFn,
    drs_load_settings: DrsLoadSettingsFn,
    drs_save_settings: DrsSaveSettingsFn,
    drs_get_base_profile: DrsGetBaseProfileFn,
    drs_get_setting: DrsGetSettingFn,
    drs_set_setting: DrsSetSettingFn,
    drs_delete_setting: DrsDeleteSettingFn,
}

unsafe fn resolve<T: Copy>(qi: QueryInterfaceFn, id: u32) -> Result<T> {
    let ptr = qi(id);
    if ptr.is_null() {
        return Err(CoreError::Command(format!(
            "nvapi_QueryInterface returned null for 0x{id:08X}"
        )));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

impl NvApi {
    fn load() -> Result<Self> {
        unsafe {
            let lib = Library::new("nvapi64.dll")
                .map_err(|e| CoreError::NotFound(format!("nvapi64.dll unavailable: {e}")))?;
            let qi: QueryInterfaceFn = *lib
                .get::<QueryInterfaceFn>(b"nvapi_QueryInterface\0")
                .map_err(|e| CoreError::Command(format!("nvapi_QueryInterface missing: {e}")))?;

            let init: NvInitializeFn = resolve(qi, ID_NVAPI_INITIALIZE)?;
            let status = init();
            if status != NVAPI_OK {
                return Err(CoreError::NotFound(format!(
                    "NvAPI_Initialize failed with status {status}"
                )));
            }

            Ok(Self {
                drs_create_session: resolve(qi, ID_NVAPI_DRS_CREATE_SESSION)?,
                drs_destroy_session: resolve(qi, ID_NVAPI_DRS_DESTROY_SESSION)?,
                drs_load_settings: resolve(qi, ID_NVAPI_DRS_LOAD_SETTINGS)?,
                drs_save_settings: resolve(qi, ID_NVAPI_DRS_SAVE_SETTINGS)?,
                drs_get_base_profile: resolve(qi, ID_NVAPI_DRS_GET_BASE_PROFILE)?,
                drs_get_setting: resolve(qi, ID_NVAPI_DRS_GET_SETTING)?,
                drs_set_setting: resolve(qi, ID_NVAPI_DRS_SET_SETTING)?,
                drs_delete_setting: resolve(qi, ID_NVAPI_DRS_DELETE_PROFILE_SETTING)?,
                _lib: lib,
            })
        }
    }

    fn with_base_profile<T>(
        &self,
        f: impl FnOnce(*mut c_void, *mut c_void) -> Result<T>,
    ) -> Result<T> {
        struct SessionGuard<'a> {
            destroy: DrsDestroySessionFn,
            session: *mut c_void,
            _marker: std::marker::PhantomData<&'a ()>,
        }
        impl Drop for SessionGuard<'_> {
            fn drop(&mut self) {
                if !self.session.is_null() {
                    unsafe {
                        (self.destroy)(self.session);
                    }
                }
            }
        }

        unsafe {
            let mut session: *mut c_void = null_mut();
            let s = (self.drs_create_session)(&mut session);
            if s != NVAPI_OK || session.is_null() {
                return Err(CoreError::Command(format!(
                    "NvAPI_DRS_CreateSession failed: {s}"
                )));
            }
            let _guard = SessionGuard {
                destroy: self.drs_destroy_session,
                session,
                _marker: std::marker::PhantomData,
            };

            let s = (self.drs_load_settings)(session);
            if s != NVAPI_OK {
                return Err(CoreError::Command(format!(
                    "NvAPI_DRS_LoadSettings failed: {s}"
                )));
            }

            let mut profile: *mut c_void = null_mut();
            let s = (self.drs_get_base_profile)(session, &mut profile);
            if s != NVAPI_OK || profile.is_null() {
                return Err(CoreError::Command(format!(
                    "NvAPI_DRS_GetBaseProfile failed: {s}"
                )));
            }

            f(session, profile)
        }
    }
}

pub fn drs_get(setting_id: u32) -> Result<Option<u32>> {
    let api = NvApi::load()?;
    api.with_base_profile(|session, profile| unsafe {
        let mut setting: NvDrsSetting = zeroed();
        setting.version = NVDRS_SETTING_VER1;
        let s = (api.drs_get_setting)(session, profile, setting_id, &mut setting);
        if s == NVAPI_SETTING_NOT_FOUND {
            return Ok(None);
        }
        if s != NVAPI_OK {
            return Err(CoreError::Command(format!(
                "NvAPI_DRS_GetSetting(0x{setting_id:08X}) failed: {s}"
            )));
        }
        if setting.is_current_predefined != 0 {
            return Ok(None);
        }
        if setting.setting_type != NVDRS_DWORD_TYPE {
            return Err(CoreError::Command(format!(
                "NVDRS setting 0x{setting_id:08X} has unexpected type {}",
                { setting.setting_type }
            )));
        }
        Ok(Some(setting.current.u32_value))
    })
}

pub fn drs_set(setting_id: u32, value: Option<u32>) -> Result<()> {
    let api = NvApi::load()?;
    api.with_base_profile(|session, profile| unsafe {
        match value {
            Some(v) => {
                let mut setting: NvDrsSetting = zeroed();
                setting.version = NVDRS_SETTING_VER1;
                setting.setting_id = setting_id;
                setting.setting_type = NVDRS_DWORD_TYPE;
                setting.current.u32_value = v;
                let s = (api.drs_set_setting)(session, profile, &mut setting);
                if s != NVAPI_OK {
                    return Err(CoreError::Command(format!(
                        "NvAPI_DRS_SetSetting(0x{setting_id:08X}) failed: {s}"
                    )));
                }
            }
            None => {
                let s = (api.drs_delete_setting)(session, profile, setting_id);
                if s != NVAPI_OK && s != NVAPI_SETTING_NOT_FOUND {
                    return Err(CoreError::Command(format!(
                        "NvAPI_DRS_DeleteProfileSetting(0x{setting_id:08X}) failed: {s}"
                    )));
                }
            }
        }
        let s = (api.drs_save_settings)(session);
        if s != NVAPI_OK {
            return Err(CoreError::Command(format!(
                "NvAPI_DRS_SaveSettings failed: {s}"
            )));
        }
        let _ = null::<u8>();
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvdrs_setting_layout_matches_nvapi_header() {
        assert_eq!(size_of::<NvDrsBinarySetting>(), 4100);
        assert_eq!(size_of::<NvDrsSetting>(), 12320);
        assert_eq!(NVDRS_SETTING_VER1, 12320 | (1 << 16));
    }
}
