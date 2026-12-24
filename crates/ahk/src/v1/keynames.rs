//! Thin wrapper forwarding v1 `GetKeyName`/`GetKeyVK`/`GetKeySC` to the
//! dialect-neutral Windows key tables in `crate::core_ops::keynames`.

pub(crate) use crate::core_ops::keynames::{get_key_name, get_key_sc, get_key_vk};
