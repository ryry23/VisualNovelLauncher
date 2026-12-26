use crate::capabilities::PlatformCapabilities;
use crate::ports::{
    ClockPort, DisplayPort, DpiPort, IconPort, ProcessPort, StoragePort, TargetResolverPort,
    TrayPort,
};
use std::sync::Arc;
use vnl_domain::{AppProfile, RawIcon, mark_profile_launched};

pub struct AppServices {
    pub capabilities: PlatformCapabilities,
    pub display: Arc<dyn DisplayPort>,
    pub dpi: Arc<dyn DpiPort>,
    pub target_resolver: Arc<dyn TargetResolverPort>,
    pub process: Arc<dyn ProcessPort>,
    pub icon: Arc<dyn IconPort>,
    pub tray: Arc<dyn TrayPort>,
    pub storage: Arc<dyn StoragePort>,
    pub clock: Arc<dyn ClockPort>,
}

impl AppServices {
    pub fn record_launch_timestamp(&self, profile_index: usize, expected_path: &str) -> String {
        let timestamp = self.clock.current_local_timestamp();
        if let Ok(mut list) = self.storage.load_profiles()
            && mark_profile_launched(&mut list, profile_index, expected_path, timestamp.clone())
        {
            let _ = self.storage.save_profiles(&list);
        }
        timestamp
    }

    pub fn load_raw_icons_for_profiles(&self, profiles: &[AppProfile]) -> Vec<Option<RawIcon>> {
        profiles
            .iter()
            .map(|p| {
                let target = self.target_resolver.resolve(&p.path, &p.arguments);
                self.icon.extract_icon(&target.icon_path)
            })
            .collect()
    }
}
