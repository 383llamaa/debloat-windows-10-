use crate::util;

pub fn create() -> Result<(), String> {
    util::ps(
        "Enable-ComputerRestore -Drive ($env:SystemDrive+'\\');\
         Checkpoint-Computer -Description 'WinTune restore point' -RestorePointType MODIFY_SETTINGS -WarningAction Stop",
    )
    .map(|_| ())
    .map_err(|e| format!("{e} (Windows normally allows one restore point per 24 hours and requires administrator rights)"))
}
