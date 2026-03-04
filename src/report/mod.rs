pub mod html;
pub mod terminal;

use crate::analyze::critical_path::CriticalPathReport;
use crate::analyze::security::SecurityReport;
use crate::analyze::timing::TimingReport;
use crate::analyze::unused::UnusedReport;

pub struct GeistReport {
    pub security: Option<SecurityReport>,
    pub timing: Option<TimingReport>,
    pub members: Vec<MemberReport>,
    pub project_name: String,
}

pub struct MemberReport {
    pub name: String,
    pub unused: UnusedReport,
    pub critical_path: CriticalPathReport,
}
