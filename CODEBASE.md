# CODEBASE.md: ryoiki Semantic Digest

> **Notice**: AI-optimized semantic index. Do not write narrative prose. Keep token density high.

## 1. System Topology & Data Flow
```text
Entrypoint ──> CLI/Parser ──> Domain Logic ──> Infra/IO
```

## 2. Global Constraints & Architecture Patterns
- **Primary Language**: Rust 2021 edition
- **Architectural Paradigm**: Role-based (domain/, infra/, api/cli/, tui/)
- **Hard Constraints**: <400 lines/file, <60 lines/fn, zero production unwrap(), 0 warnings.
- **Target Distribution**: Linux x86_64 standalone binary

## 3. Module & Interface Skeleton

### `src/auto_poweron/rtc.rs` (Role: general, Lines: 89)
- **Responsibility**: Core general logic in src/auto_poweron/rtc.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use std :: fs , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn read_wakealarm () -> Option < u64 >
  fn supported () -> bool
  fn rtcwake_path () -> & 'static str
  fn set_alarm (delay_secs : u32) -> Result < String >
  ```

### `src/auto_poweron/systemd.rs` (Role: general, Lines: 99)
- **Responsibility**: Core general logic in src/auto_poweron/systemd.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use std :: path :: Path , use std :: process :: Command , use crate :: charge_limit :: sysfs :: write_privileged_file 
- **Public Functions & Signatures**:
  ```rust
  fn setup (enable : bool , delay_secs : u32) -> Result < () >
  fn unit_enabled () -> bool
  ```

### `src/auto_poweron.rs` (Role: general, Lines: 195)
- **Responsibility**: Core general logic in src/auto_poweron.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use crate :: settings :: { AutoPoweronSettings , MAX_AUTO_POWERON_DELAY , MIN_AUTO_POWERON_DELAY } 
- **Public Functions & Signatures**:
  ```rust
  fn run () -> Result < () >
  fn apply_programmatic (enable : bool , delay_secs : u32) -> Result < String >
  fn status () -> String
  fn set_battery_delay (delay_secs : u32) -> Result < String >
  fn configured_delay () -> u32
  fn configured_battery_delay () -> u32
  fn write_battery_marker () -> Result < () >
  fn handle_cli_args (action : & str , value : Option < & str >) -> Result < () >
  fn handle_cli (action : & str) -> Result < () >
  ```

### `src/auto_update.rs` (Role: general, Lines: 247)
- **Responsibility**: Core general logic in src/auto_update.rs
- **Imports**: use std :: env , use std :: fs , use std :: io :: { self , IsTerminal } , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use std :: sync :: mpsc :: { self , Receiver } , use std :: thread , use std :: time :: { SystemTime , UNIX_EPOCH } 
- **Public Functions & Signatures**:
  ```rust
  fn spawn_background_check () -> Option < Receiver < String > >
  fn report_if_ready (rx : Option < Receiver < String > >)
  ```

### `src/bot/access.rs` (Role: general, Lines: 216)
- **Responsibility**: Core general logic in src/bot/access.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use std :: collections :: BTreeSet , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: sync :: { Arc , Mutex } 
- **Types & Enums**:
  ```rust
  pub struct AccessControl
  pub enum AccessAction
  ```
- **Public Functions & Signatures**:
  ```rust
  fn load () -> Self
  fn with_path (path : PathBuf) -> Self
  fn is_authorized (& self , user_id : i64) -> bool
  fn is_pending (& self , user_id : i64) -> bool
  fn mark_pending (& self , user_id : i64) -> bool
  fn clear_pending (& self , user_id : i64)
  fn approve (& self , user_id : i64) -> Result < () >
  fn state_path () -> PathBuf
  fn parse_callback (data : & str) -> Option < (AccessAction , i64) >
  ```

### `src/bot/actions.rs` (Role: general, Lines: 324)
- **Responsibility**: Core general logic in src/bot/actions.rs
- **Imports**: use anyhow :: { bail , Result } , use std :: process :: Command , use crate :: notify :: client :: escape_html , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn handle_charge_limit (arg : & str) -> String
  fn handle_auto_poweron (arg : & str) -> String
  fn execute_reboot () -> Result < String >
  fn execute_poweroff () -> Result < String >
  fn handle_self_update () -> String
  ```

### `src/bot/callbacks.rs` (Role: general, Lines: 328)
- **Responsibility**: Core general logic in src/bot/callbacks.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use super :: actions :: { execute_poweroff , execute_reboot } , use super :: client :: edit_message , use super :: maintenance :: { handle_bot_audio , handle_bot_check , handle_bot_organize , handle_bot_prune , handle_bot_sync , handle_bot_zombie , } , use super :: services :: { get_docker_containers , get_managed_services } , use super :: system :: collect_system_metrics , use super :: torrents :: render_torrent_report , use super :: ui :: { render_docker_view , render_maintenance_view , render_services_view , render_storage_view , render_system_view , render_unified_status , } , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn handle_callback_query (client : & Client , config : & TelegramConfig , prompts : & crate :: bot :: prompts :: Prompts , data : & str , msg_id : i64 ,) -> Result < () >
  ```

### `src/bot/client.rs` (Role: cli, Lines: 204)
- **Responsibility**: Core cli logic in src/bot/client.rs
- **Imports**: use anyhow :: { Context , Result } , use reqwest :: blocking :: Client , use serde_json :: json , use super :: types :: { FileResult , InlineKeyboardMarkup , TelegramResponse , Update } , use crate :: notify :: client :: finalize_telegram_message 
- **Public Functions & Signatures**:
  ```rust
  fn fetch_updates (client : & Client , token : & str , offset : i64) -> Result < Vec < Update > >
  fn reply (client : & Client , token : & str , chat_id : & str , text : & str) -> Result < () >
  fn reply_with_keyboard (client : & Client , token : & str , chat_id : & str , text : & str , keyboard : & InlineKeyboardMarkup ,) -> Result < () >
  fn reply_with_keyboard_id (client : & Client , token : & str , chat_id : & str , text : & str , keyboard : & InlineKeyboardMarkup ,) -> Result < i64 >
  fn edit_message (client : & Client , token : & str , chat_id : & str , message_id : i64 , text : & str , keyboard : Option < & InlineKeyboardMarkup > ,) -> Result < () >
  fn delete_message (client : & Client , token : & str , chat_id : & str , message_id : i64) -> Result < () >
  fn answer_callback (client : & Client , token : & str , callback_id : & str , toast : Option < & str > ,) -> Result < () >
  fn send_typing (client : & Client , token : & str , chat_id : & str)
  fn set_commands (client : & Client , token : & str) -> Result < () >
  fn download_telegram_file (client : & Client , token : & str , file_id : & str ,) -> Result < (String , Vec < u8 >) >
  ```

### `src/bot/dub/render.rs` (Role: general, Lines: 286)
- **Responsibility**: Core general logic in src/bot/dub/render.rs
- **Imports**: use std :: path :: Path , use super :: super :: types :: { InlineKeyboardButton , InlineKeyboardMarkup } , use crate :: modules :: media :: audio :: assign :: { collect_language_options , find_multi_entry , list_multi_entries , resolve_original_hint , MultiEntry , } , use crate :: notify :: client :: escape_html , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn render_dub_list (root : & Path , page : usize , filter : & str) -> (String , InlineKeyboardMarkup)
  fn render_dub_detail (root : & Path , id : & str) -> (String , InlineKeyboardMarkup)
  ```

### `src/bot/dub.rs` (Role: general, Lines: 159)
- **Responsibility**: Core general logic in src/bot/dub.rs
- **Imports**: use reqwest :: blocking :: Client , use std :: path :: Path , use super :: client :: edit_message , use super :: types :: InlineKeyboardMarkup , use crate :: modules :: media :: audio :: assign :: { find_multi_entry , strip_or_assign_multi } , use crate :: modules :: media :: organizer :: pathing :: get_jellyfin_media_dir , use crate :: notify :: client :: escape_html , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style , pub use render :: { render_dub_detail , render_dub_list } 
- **Public Functions & Signatures**:
  ```rust
  fn render_dub_command (filter : & str) -> (String , InlineKeyboardMarkup)
  fn handle_dub_callback (client : & Client , config : & TelegramConfig , data : & str , msg_id : i64 ,) -> bool
  ```

### `src/bot/gate.rs` (Role: general, Lines: 118)
- **Responsibility**: Core general logic in src/bot/gate.rs
- **Imports**: use reqwest :: blocking :: Client , use super :: access :: AccessControl , use super :: client :: { reply , reply_with_keyboard } , use super :: keyboards :: access_request_keyboard , use super :: router :: extract_command , use super :: types :: { Message , User } , use crate :: notify :: client :: escape_html , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style 

### `src/bot/keyboards.rs` (Role: general, Lines: 282)
- **Responsibility**: Core general logic in src/bot/keyboards.rs
- **Imports**: use super :: types :: { InlineKeyboardButton , InlineKeyboardMarkup } 
- **Public Functions & Signatures**:
  ```rust
  fn status_keyboard () -> InlineKeyboardMarkup
  fn system_keyboard () -> InlineKeyboardMarkup
  fn storage_keyboard () -> InlineKeyboardMarkup
  fn docker_keyboard () -> InlineKeyboardMarkup
  fn services_keyboard () -> InlineKeyboardMarkup
  fn torrents_keyboard (page : usize , total_pages : usize) -> InlineKeyboardMarkup
  fn maintenance_keyboard () -> InlineKeyboardMarkup
  fn language_keyboard (id : & str , candidates : & [String] , recommended : Option < & str > ,) -> InlineKeyboardMarkup
  fn seedr_queue_keyboard (hash : & str) -> InlineKeyboardMarkup
  fn access_request_keyboard (user_id : i64) -> InlineKeyboardMarkup
  fn reboot_keyboard () -> InlineKeyboardMarkup
  fn poweroff_keyboard () -> InlineKeyboardMarkup
  fn help_keyboard () -> InlineKeyboardMarkup
  fn action_done_keyboard (back_cb : & str , back_label : & str) -> InlineKeyboardMarkup
  ```

### `src/bot/maintenance/sync.rs` (Role: general, Lines: 167)
- **Responsibility**: Core general logic in src/bot/maintenance/sync.rs
- **Imports**: use anyhow :: Result , use std :: sync :: atomic :: { AtomicBool , Ordering } , use std :: sync :: { Arc , OnceLock } , use crate :: notify :: client :: escape_html , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn handle_bot_sync () -> String
  ```

### `src/bot/maintenance.rs` (Role: general, Lines: 370)
- **Responsibility**: Core general logic in src/bot/maintenance.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use std :: time :: Duration , use crate :: modules :: torrent :: api :: { self , TorrentInfo } , use crate :: notify :: client :: escape_html , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style , use crate :: runner :: Runner , pub use sync :: handle_bot_sync 
- **Public Functions & Signatures**:
  ```rust
  fn start_trash_reaper ()
  fn start_zombie_reaper (config : TelegramConfig)
  fn sweep_incomplete_live (config : & TelegramConfig , dry_run : bool ,) -> Result < crate :: modules :: media :: organizer :: cleanup :: ZombieReport >
  fn handle_bot_organize (config : & TelegramConfig) -> Result < String >
  fn handle_bot_library () -> Vec < String >
  fn handle_bot_prune () -> Result < String >
  fn handle_bot_zombie () -> Result < String >
  fn handle_bot_audio (action : & str) -> Result < String >
  fn handle_bot_check () -> String
  ```

### `src/bot/prompts.rs` (Role: general, Lines: 112)
- **Responsibility**: Core general logic in src/bot/prompts.rs
- **Imports**: use std :: collections :: HashMap , use std :: sync :: { Arc , Mutex } , use std :: time :: Duration 
- **Types & Enums**:
  ```rust
  pub struct PendingPrompt
  ```
- **Public Functions & Signatures**:
  ```rust
  fn new_registry () -> Prompts
  fn register (prompts : & Prompts , hash : & str , msg_id : i64)
  fn take (prompts : & Prompts , hash : & str) -> Option < PendingPrompt >
  fn spawn_timeout < F > (prompts : & Prompts , hash : & str , timeout_secs : u64 , on_timeout : F) where F : FnOnce (i64) + Send + 'static ,
  ```

### `src/bot/router/commands.rs` (Role: general, Lines: 383)
- **Responsibility**: Core general logic in src/bot/router/commands.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use super :: super :: actions :: { handle_auto_poweron , handle_charge_limit , handle_self_update } , use super :: super :: client :: { reply , reply_with_keyboard } , use super :: super :: keyboards :: { action_done_keyboard , help_keyboard } , use super :: super :: maintenance :: { handle_bot_audio , handle_bot_check , handle_bot_library , handle_bot_organize , handle_bot_prune , handle_bot_sync , handle_bot_zombie , } , use super :: super :: services :: { get_docker_containers , get_docker_logs , get_managed_services , restart_docker_container , restart_managed_service , } , use super :: super :: system :: collect_system_metrics , use super :: super :: torrents :: { handle_seedr_cmd , pause_all , render_torrent_report , resume_all } , use super :: super :: ui :: { render_docker_view , render_poweroff_confirm , render_reboot_confirm , render_services_view , render_storage_view , render_system_view , render_unified_status , } , use crate :: notify :: client :: escape_html , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style 

### `src/bot/router.rs` (Role: general, Lines: 395)
- **Responsibility**: Core general logic in src/bot/router.rs
- **Imports**: use reqwest :: blocking :: Client , use super :: access :: { self , AccessAction , AccessControl } , use super :: callbacks :: handle_callback_query , use super :: client :: { answer_callback , download_telegram_file , edit_message , reply , reply_with_keyboard_id , send_typing , } , use super :: gate :: handle_untrusted_message , use super :: torrents :: { handle_magnet , handle_torrent_file , MagnetOutcome } , use super :: types :: { CallbackQuery , Message } , use crate :: notify :: client :: escape_html , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style , use commands :: dispatch_command 
- **Public Functions & Signatures**:
  ```rust
  fn route_message (client : & Client , config : & TelegramConfig , prompts : & crate :: bot :: prompts :: Prompts , access : & AccessControl , msg : Message ,)
  fn route_callback (client : & Client , config : & TelegramConfig , prompts : & crate :: bot :: prompts :: Prompts , access : & AccessControl , cb : CallbackQuery ,)
  fn extract_command (text : & str) -> Option < (& str , & str) >
  fn extract_magnet (text : & str) -> Option < String >
  ```

### `src/bot/services.rs` (Role: general, Lines: 284)
- **Responsibility**: Core general logic in src/bot/services.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use std :: process :: Command 
- **Types & Enums**:
  ```rust
  pub struct ContainerInfo
  pub struct ServiceInfo
  ```
- **Public Functions & Signatures**:
  ```rust
  fn get_docker_containers () -> Result < Vec < ContainerInfo > >
  fn restart_docker_container (name : & str) -> Result < String >
  fn get_docker_logs (name : & str , tail : usize) -> Result < String >
  fn get_managed_services () -> Vec < ServiceInfo >
  fn resolve_managed_unit (name : & str) -> Option < (& 'static str , bool) >
  fn restart_managed_service (name : & str) -> Result < String >
  ```

### `src/bot/smoke_tests.rs` (Role: general, Lines: 383)
- **Responsibility**: Core general logic in src/bot/smoke_tests.rs
- **Imports**: use super :: actions :: handle_charge_limit , use super :: maintenance :: { handle_bot_audio , handle_bot_check } , use super :: router :: extract_command , use super :: services :: { get_docker_containers , get_docker_logs , get_managed_services , resolve_managed_unit , } , use super :: system :: collect_system_metrics , use super :: torrents :: { handle_seedr_cmd , render_torrent_report , seedr_magnet_target } , use super :: ui :: { render_docker_view , render_maintenance_view , render_poweroff_confirm , render_reboot_confirm , render_services_view , render_storage_view , render_system_view , } , use crate :: modules :: torrent :: { api , queue , report , seedr , seedr_retry , seedr_tasks } , use crate :: notify :: config :: TelegramConfig 

### `src/bot/system.rs` (Role: general, Lines: 265)
- **Responsibility**: Core general logic in src/bot/system.rs
- **Imports**: use std :: ffi :: CString , use std :: fs , use std :: mem :: MaybeUninit , use std :: path :: Path , use std :: process :: Command , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: power :: { is_ac_online , read_battery_percent , read_battery_status , read_cpu_temp , read_cpu_usage , } , use crate :: notify :: system :: { get_hostname , get_kernel , get_memory_stats , get_public_ip , get_tailscale_ip , get_uptime , } 
- **Types & Enums**:
  ```rust
  pub struct DiskMount
  pub struct SystemMetrics
  ```
- **Public Functions & Signatures**:
  ```rust
  fn collect_system_metrics (config : & TelegramConfig) -> SystemMetrics
  fn get_load_averages () -> (f32 , f32 , f32)
  fn get_swap_stats () -> (u64 , u64)
  fn get_local_ip () -> String
  fn get_disk_info (path : & str) -> Option < (u64 , u64 , u64) >
  ```

### `src/bot/torrents/seedr_cmd.rs` (Role: general, Lines: 114)
- **Responsibility**: Core general logic in src/bot/torrents/seedr_cmd.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use crate :: modules :: torrent :: api , use crate :: modules :: torrent :: scheduler :: { self , SubmitOutcome } , use crate :: modules :: torrent :: seedr , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style , use super :: { check_and_restore , duplicate_message , event_view , seedr_magnet_target , started_message , } 
- **Public Functions & Signatures**:
  ```rust
  fn handle_seedr_cmd (client : & Client , config : & TelegramConfig , target : & str) -> String
  fn handle_torrent_file (client : & Client , config : & TelegramConfig , fname : & str , bytes : Vec < u8 > ,) -> Result < String >
  ```

### `src/bot/torrents.rs` (Role: general, Lines: 366)
- **Responsibility**: Core general logic in src/bot/torrents.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use std :: collections :: HashMap , use std :: time :: Duration , use crate :: modules :: torrent :: api :: { self , TorrentInfo } , use crate :: modules :: torrent :: notify , use crate :: modules :: torrent :: report :: { clamp_torrent_page , format_status_report , torrent_page_count , } , use crate :: modules :: torrent :: seedr , use crate :: notify :: config :: TelegramConfig , use crate :: notify :: style , use super :: keyboards :: torrents_keyboard , use super :: types :: InlineKeyboardMarkup , use crate :: modules :: torrent :: dedup :: { self , Availability } , use crate :: modules :: torrent :: scheduler :: { self , SubmitOutcome } , pub use seedr_cmd :: { handle_seedr_cmd , handle_torrent_file } 
- **Types & Enums**:
  ```rust
  pub enum MagnetOutcome
  ```
- **Public Functions & Signatures**:
  ```rust
  fn get_torrents (client : & Client , url : & str) -> Result < Vec < TorrentInfo > >
  fn render_torrent_report (client : & Client , url : & str , page : usize ,) -> Result < (String , InlineKeyboardMarkup) >
  fn pause_all (client : & Client , url : & str) -> Result < () >
  fn resume_all (client : & Client , url : & str) -> Result < () >
  fn handle_magnet (client : & Client , config : & TelegramConfig , magnet : & str) -> MagnetOutcome
  fn start_torrent_monitor (config : TelegramConfig)
  ```

### `src/bot/types.rs` (Role: general, Lines: 179)
- **Responsibility**: Core general logic in src/bot/types.rs
- **Imports**: use serde :: { Deserialize , Serialize } 
- **Types & Enums**:
  ```rust
  pub struct TelegramResponse
  pub struct Update
  pub struct Message
  pub struct Chat
  pub struct CallbackQuery
  pub struct User
  pub struct Document
  pub struct FileResult
  pub struct InlineKeyboardMarkup
  pub struct InlineKeyboardButton
  ```
- **Public Functions & Signatures**:
  ```rust
  fn display_name (& self) -> String
  fn callback (text : & str , data : & str) -> Self
  fn primary (text : & str , data : & str) -> Self
  fn success (text : & str , data : & str) -> Self
  fn danger (text : & str , data : & str) -> Self
  ```

### `src/bot/ui.rs` (Role: tui, Lines: 396)
- **Responsibility**: Core tui logic in src/bot/ui.rs
- **Imports**: use super :: keyboards :: { docker_keyboard , maintenance_keyboard , poweroff_keyboard , reboot_keyboard , services_keyboard , status_keyboard , storage_keyboard , system_keyboard , } , use super :: services :: { ContainerInfo , ServiceInfo } , use super :: system :: { DiskMount , SystemMetrics } , use super :: types :: InlineKeyboardMarkup , use crate :: modules :: media :: disk :: format_bytes , use crate :: notify :: client :: escape_html , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn render_unified_status (sys : & SystemMetrics , torrent_count : usize , active_containers : usize ,) -> (String , InlineKeyboardMarkup)
  fn render_system_view (sys : & SystemMetrics) -> (String , InlineKeyboardMarkup)
  fn render_storage_view (disks : & [DiskMount] , gdrive : Option < & str > ,) -> (String , InlineKeyboardMarkup)
  fn render_docker_view (containers : & [ContainerInfo]) -> (String , InlineKeyboardMarkup)
  fn render_services_view (services : & [ServiceInfo]) -> (String , InlineKeyboardMarkup)
  fn render_maintenance_view () -> (String , InlineKeyboardMarkup)
  fn render_reboot_confirm () -> (String , InlineKeyboardMarkup)
  fn render_poweroff_confirm () -> (String , InlineKeyboardMarkup)
  fn make_progress_bar (pct : u8 , width : usize) -> String
  ```

### `src/bot.rs` (Role: general, Lines: 254)
- **Responsibility**: Core general logic in src/bot.rs
- **Imports**: use anyhow :: { Context , Result } , use reqwest :: blocking :: Client , use serde :: { Deserialize , Serialize } , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: sync :: atomic :: { AtomicUsize , Ordering } , use std :: sync :: Arc , use std :: time :: Duration , use crate :: notify :: config :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn run_bot () -> Result < () >
  fn handle_zombie (dry_run : bool) -> Result < () >
  ```

### `src/charge_limit/guide.rs` (Role: tui, Lines: 117)
- **Responsibility**: Core tui logic in src/charge_limit/guide.rs
- **Imports**: use anyhow :: Result , use colored :: Colorize , use std :: fs , use std :: path :: { Path , PathBuf } 
- **Public Functions & Signatures**:
  ```rust
  fn detect_vendor () -> String
  fn detect_model () -> String
  fn config_path () -> PathBuf
  fn save_charge_limit_config (limit : u8) -> Result < PathBuf >
  fn load_configured_limit () -> Option < u8 >
  fn print_unsupported_hardware_guide (vendor : & str , model : & str , target_limit : u8)
  ```

### `src/charge_limit/hp_acpi.rs` (Role: general, Lines: 277)
- **Responsibility**: Core general logic in src/charge_limit/hp_acpi.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use std :: path :: Path , use std :: process :: Command , use super :: sysfs :: { read_privileged_file , write_privileged_file } 
- **Types & Enums**:
  ```rust
  pub enum HpChargeMode
  ```
- **Public Functions & Signatures**:
  ```rust
  fn hex_arg (self) -> & 'static str
  fn label (self) -> & 'static str
  fn is_hp_acpi_supported () -> bool
  fn call_acpi (call_str : & str) -> Result < String >
  fn get_hp_charge_mode () -> Result < HpChargeMode >
  fn set_hp_charge_mode (mode : HpChargeMode) -> Result < () >
  fn regulate_hp_battery (target_limit : u8 , current_pct : u8 , ac_online : bool ,) -> Result < HpChargeMode >
  ```

### `src/charge_limit/sysfs.rs` (Role: general, Lines: 157)
- **Responsibility**: Core general logic in src/charge_limit/sysfs.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use std :: fs , use std :: io :: Write , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn apply_sysfs_limit (battery : & Path , limit : u8) -> Result < () >
  fn battery_name (battery : & Path) -> String
  fn persist_udev_rule (battery : & Path , limit : u8) -> Result < () >
  fn persist_systemd_service (battery : & Path , limit : u8) -> Result < () >
  fn write_privileged_file (path : & Path , content : & str) -> Result < () >
  fn read_privileged_file (path : & Path) -> Result < String >
  ```

### `src/charge_limit/tlp.rs` (Role: general, Lines: 168)
- **Responsibility**: Core general logic in src/charge_limit/tlp.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command , use super :: guide :: detect_vendor , use super :: sysfs :: write_privileged_file , use super :: MIN_LIMIT 
- **Public Functions & Signatures**:
  ```rust
  fn is_tlp_supported_for_hardware () -> bool
  fn apply_tlp_limit (limit : u8) -> Result < () >
  fn ensure_tlp_installed () -> Result < () >
  fn configure_tlp_thresholds (stop : u8) -> Result < () >
  fn update_tlp_conf (conf : & str , start : u8 , stop : u8) -> String
  fn reload_tlp () -> Result < () >
  ```

### `src/charge_limit.rs` (Role: general, Lines: 266)
- **Responsibility**: Core general logic in src/charge_limit.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: fs , use std :: io :: { self , BufRead , Write } , use std :: path :: { Path , PathBuf } , use std :: process :: Command , pub use guide :: load_configured_limit 
- **Types & Enums**:
  ```rust
  pub enum Backend
  ```
- **Public Functions & Signatures**:
  ```rust
  fn detect_backend () -> Result < Backend >
  fn run (yes : bool) -> Result < () >
  fn apply_limit_programmatic (limit : u8) -> Result < String >
  ```

### `src/configs.rs` (Role: general, Lines: 160)
- **Responsibility**: Core general logic in src/configs.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: fs , use std :: io :: Write , use std :: path :: Path , use std :: process :: { Command , Stdio } 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_dotfiles (home : & str) -> Result < () >
  ```

### `src/main.rs` (Role: general, Lines: 321)
- **Responsibility**: Core general logic in src/main.rs
- **Imports**: use anyhow :: Result , use clap :: { Parser , Subcommand } , use colored :: Colorize , use runner :: Runner , use std :: io :: IsTerminal 

### `src/modules/cli_tools.rs` (Role: cli, Lines: 52)
- **Responsibility**: Core cli logic in src/modules/cli_tools.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use std :: fs , use std :: io :: Write , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/dev_runtimes.rs` (Role: general, Lines: 54)
- **Responsibility**: Core general logic in src/modules/dev_runtimes.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use std :: fs , use std :: io :: Write , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/docker.rs` (Role: general, Lines: 63)
- **Responsibility**: Core general logic in src/modules/docker.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/dubstrip.rs` (Role: general, Lines: 67)
- **Responsibility**: Core general logic in src/modules/dubstrip.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use colored :: Colorize , use std :: io :: { self , BufRead , Write } , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  ```

### `src/modules/essentials.rs` (Role: general, Lines: 60)
- **Responsibility**: Core general logic in src/modules/essentials.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use colored :: Colorize , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/git_ssh.rs` (Role: general, Lines: 250)
- **Responsibility**: Core general logic in src/modules/git_ssh.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: io :: { self , BufRead , Write } , use std :: path :: { Path , PathBuf } 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  ```

### `src/modules/headless_audio.rs` (Role: general, Lines: 69)
- **Responsibility**: Core general logic in src/modules/headless_audio.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: { Path , PathBuf } 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/jellyfin/api.rs` (Role: api, Lines: 193)
- **Responsibility**: Core api logic in src/modules/jellyfin/api.rs
- **Imports**: use anyhow :: { Context , Result } , use reqwest :: blocking :: Client , use std :: path :: Path , use std :: time :: Duration , use crate :: notify :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn trigger_library_refresh (client : & Client , base_url : & str , api_key : Option < & str > ,) -> Result < () >
  fn refresh_library_auto () -> Result < () >
  fn refresh_library_async ()
  ```

### `src/modules/jellyfin/backup.rs` (Role: general, Lines: 253)
- **Responsibility**: Core general logic in src/modules/jellyfin/backup.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use clap :: Subcommand , use colored :: Colorize , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use std :: time :: Instant , use super :: timer , use crate :: modules :: rclone , use crate :: notify :: client :: format_card , use crate :: notify :: TelegramConfig 
- **Types & Enums**:
  ```rust
  pub enum BackupSubcommand
  ```
- **Public Functions & Signatures**:
  ```rust
  fn handle_cli (sub : BackupSubcommand) -> Result < () >
  fn run_backup_now () -> Result < () >
  fn list_backups () -> Result < () >
  fn setup_schedule () -> Result < () >
  ```

### `src/modules/jellyfin/encoding.rs` (Role: general, Lines: 163)
- **Responsibility**: Core general logic in src/modules/jellyfin/encoding.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: fs , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn provision_hardware_encoding (base_dir : & Path , dry_run : bool) -> Result < () >
  fn patch_encoding_xml (content : & str) -> String
  ```

### `src/modules/jellyfin/kodi.rs` (Role: general, Lines: 129)
- **Responsibility**: Core general logic in src/modules/jellyfin/kodi.rs
- **Imports**: use anyhow :: { Context , Result } , use clap :: Subcommand , use colored :: Colorize , use std :: fs , use std :: path :: PathBuf 
- **Types & Enums**:
  ```rust
  pub enum KodiSubcommand
  ```
- **Public Functions & Signatures**:
  ```rust
  fn handle_cli (sub : & KodiSubcommand) -> Result < () >
  ```

### `src/modules/jellyfin/timer.rs` (Role: general, Lines: 70)
- **Responsibility**: Core general logic in src/modules/jellyfin/timer.rs
- **Imports**: use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_backup_timer (home : & str) -> Result < () >
  fn is_timer_active () -> bool
  ```

### `src/modules/jellyfin.rs` (Role: general, Lines: 133)
- **Responsibility**: Core general logic in src/modules/jellyfin.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/media/ai/batch.rs` (Role: general, Lines: 46)
- **Responsibility**: Core general logic in src/modules/media/ai/batch.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use std :: collections :: HashMap , use super :: super :: probe :: MediaProbe , use super :: super :: MediaInfo , use super :: client :: send_ai_prompt , use super :: prompt :: build_batch_prompt_with_probes , use super :: schema :: parse_batch_ai_json 
- **Public Functions & Signatures**:
  ```rust
  fn classify_media_batch (client : & Client , api_key : Option < & str > , items : & [(& str , Option < & MediaProbe >)] , series_context : Option < & str > ,) -> Result < HashMap < String , MediaInfo > >
  fn apply_probe_fallback (info : & mut MediaInfo , probe : Option < & MediaProbe >)
  ```

### `src/modules/media/ai/client.rs` (Role: cli, Lines: 187)
- **Responsibility**: Core cli logic in src/modules/media/ai/client.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use reqwest :: blocking :: Client , use serde :: Deserialize , use serde_json :: json , use std :: thread :: sleep , use std :: time :: Duration 
- **Public Functions & Signatures**:
  ```rust
  fn clean_json_text (text : & str) -> String
  fn send_ai_prompt (client : & Client , gemini_api_key : Option < & str > , prompt : & str ,) -> Result < String >
  ```

### `src/modules/media/ai/prompt.rs` (Role: general, Lines: 211)
- **Responsibility**: Core general logic in src/modules/media/ai/prompt.rs
- **Imports**: use super :: super :: probe :: MediaProbe , use std :: fmt :: Write 
- **Public Functions & Signatures**:
  ```rust
  fn build_single_prompt (raw_name : & str , probe : Option < & MediaProbe >) -> String
  fn build_batch_prompt_with_probes (items : & [(& str , Option < & MediaProbe >)] , series_context : Option < & str > ,) -> String
  fn format_probe_context (probe : Option < & MediaProbe >) -> String
  ```

### `src/modules/media/ai/schema.rs` (Role: general, Lines: 398)
- **Responsibility**: Core general logic in src/modules/media/ai/schema.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: Deserialize , use std :: path :: Path , use super :: super :: { ClassificationEngine , MediaInfo , MediaType } 
- **Types & Enums**:
  ```rust
  pub struct AiOutputSchema
  pub struct AiBatchItemSchema
  ```
- **Public Functions & Signatures**:
  ```rust
  fn parse_ai_json (json_text : & str , raw_name : & str) -> Result < MediaInfo >
  fn parse_batch_ai_json (json_text : & str) -> Result < Vec < (String , MediaInfo) > >
  fn ensure_year_in_clean_name (name : & str , year : u32) -> String
  fn ensure_language_in_clean_name (name : & str , language : & str) -> String
  fn ensure_resolution_in_clean_name (name : & str , resolution : & str) -> String
  ```

### `src/modules/media/ai.rs` (Role: general, Lines: 29)
- **Responsibility**: Core general logic in src/modules/media/ai.rs
- **Imports**: pub use batch :: classify_media_batch , pub use client :: send_ai_prompt , pub use schema :: { ensure_language_in_clean_name , ensure_resolution_in_clean_name } , use anyhow :: Result , use reqwest :: blocking :: Client , use super :: probe :: MediaProbe , use super :: MediaInfo , use prompt :: build_single_prompt , use schema :: parse_ai_json 
- **Public Functions & Signatures**:
  ```rust
  fn classify_media_ai (client : & Client , api_key : Option < & str > , raw_name : & str , probe : Option < & MediaProbe > ,) -> Result < MediaInfo >
  ```

### `src/modules/media/audio/approval/notify.rs` (Role: general, Lines: 184)
- **Responsibility**: Core general logic in src/modules/media/audio/approval/notify.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use super :: super :: super :: probe :: MediaProbe , use super :: super :: decisions :: { self , days_left , now_secs , DecisionRecord , PendingDecision } , use super :: { recommend_language , resolve } , use crate :: bot :: keyboards :: language_keyboard , use crate :: notify :: client :: { escape_html , format_card , send_alert } , use crate :: notify :: config :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn expire_overdue (config : & TelegramConfig) -> usize
  fn notify_pending (config : & TelegramConfig) -> Result < usize >
  fn render_prompt (entry : & PendingDecision) -> String
  fn list_pending_text () -> String
  ```

### `src/modules/media/audio/approval/scan.rs` (Role: general, Lines: 72)
- **Responsibility**: Core general logic in src/modules/media/audio/approval/scan.rs
- **Imports**: use anyhow :: Result , use std :: path :: Path , use super :: super :: decisions :: { self , now_secs , DecisionRecord } , use super :: { register , StageOutcome } , use crate :: modules :: media :: organizer :: find_videos_recursive , use crate :: modules :: media :: organizer :: pathing :: is_video_file , use crate :: modules :: media :: probe 
- **Public Functions & Signatures**:
  ```rust
  fn silence (id : & str) -> Result < String >
  fn scan_library (root : & Path) -> Result < usize >
  ```

### `src/modules/media/audio/approval/tests.rs` (Role: general, Lines: 135)
- **Responsibility**: Core general logic in src/modules/media/audio/approval/tests.rs
- **Imports**: use super :: super :: decisions :: DecisionStore , use super :: * , use std :: path :: PathBuf 

### `src/modules/media/audio/approval.rs` (Role: general, Lines: 254)
- **Responsibility**: Core general logic in src/modules/media/audio/approval.rs
- **Imports**: use anyhow :: Result , use reqwest :: blocking :: Client , use serde :: Deserialize , use std :: path :: { Path , PathBuf } , use super :: super :: probe :: { self , MediaProbe } , use super :: decisions :: { self , find_history , now_secs , DecisionRecord , PendingDecision } , use super :: remux :: apply_language , # [cfg (test)] pub use notify :: render_prompt , pub use notify :: { list_pending_text , notify_pending } , pub use scan :: { scan_library , silence } 
- **Types & Enums**:
  ```rust
  pub enum StageOutcome
  ```
- **Public Functions & Signatures**:
  ```rust
  fn recommend_language (client : & Client , raw_name : & str , probe : Option < & MediaProbe > ,) -> Option < String >
  fn register (stripped_path : & Path , multi_path : & Path , probe : Option < & MediaProbe > , recommended : Option < & str > ,) -> StageOutcome
  fn resolve (id : & str , chosen : & str , auto : bool) -> Result < String >
  fn recommend (name : & str , probe : Option < & MediaProbe >) -> Option < String >
  fn find_pending (id : & str) -> Option < PendingDecision >
  ```

### `src/modules/media/audio/assign/interactive.rs` (Role: general, Lines: 178)
- **Responsibility**: Core general logic in src/modules/media/audio/assign/interactive.rs
- **Imports**: use super :: multi :: { collect_language_options , collect_multi_files , collect_siblings } , use super :: { apply_language , decisions , fs , get_jellyfin_media_dir , is_video_file , language_tag_of , update_decision_store , Colorize , Path , PathBuf , Result , } 
- **Public Functions & Signatures**:
  ```rust
  fn interactive_assign () -> Result < () >
  ```

### `src/modules/media/audio/assign/multi.rs` (Role: general, Lines: 289)
- **Responsibility**: Core general logic in src/modules/media/audio/assign/multi.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: fs , use std :: path :: { Path , PathBuf } , use super :: super :: approval , use super :: super :: decisions , use super :: super :: remux :: apply_language , use super :: { language_tag_of , update_decision_store } , use crate :: modules :: media :: organizer :: find_videos_recursive , use crate :: modules :: media :: organizer :: pathing :: is_video_file , use crate :: modules :: media :: probe :: { self , MediaProbe } 
- **Types & Enums**:
  ```rust
  pub struct MultiEntry
  pub struct StripMultiReport
  ```
- **Public Functions & Signatures**:
  ```rust
  fn collect_multi_files (root : & Path) -> Vec < PathBuf >
  fn collect_siblings (parent : & Path , base_key : & str) -> Vec < (String , PathBuf) >
  fn collect_language_options (multi_path : & Path , parent : & Path , base_key : & str) -> Vec < String >
  fn list_multi_entries (root : & Path) -> Vec < MultiEntry >
  fn find_multi_entry (root : & Path , id : & str) -> Option < MultiEntry >
  fn resolve_original_hint (entry : & MultiEntry , tracks : & [String]) -> Option < String >
  fn strip_or_assign_multi (entry : & MultiEntry , language : & str) -> Result < StripMultiReport >
  ```

### `src/modules/media/audio/assign.rs` (Role: general, Lines: 248)
- **Responsibility**: Core general logic in src/modules/media/audio/assign.rs
- **Imports**: use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: { Path , PathBuf } , use super :: decisions , use super :: remux :: apply_language , use crate :: modules :: media :: audio :: decisions :: DecisionRecord , use crate :: modules :: media :: organizer :: pathing :: { get_jellyfin_media_dir , is_video_file } , use crate :: modules :: media :: probe , pub use interactive :: interactive_assign , pub use multi :: { collect_language_options , find_multi_entry , list_multi_entries , resolve_original_hint , strip_or_assign_multi , MultiEntry , } 
- **Public Functions & Signatures**:
  ```rust
  fn handle_assign (path : & str , language : & str , keep_multi : bool , keep_siblings : bool , dry_run : bool ,) -> Result < () >
  fn language_tag_of (name : & str) -> Option < String >
  ```

### `src/modules/media/audio/cleanup.rs` (Role: general, Lines: 120)
- **Responsibility**: Core general logic in src/modules/media/audio/cleanup.rs
- **Imports**: use colored :: Colorize , use std :: fs , use super :: decisions :: { self , DecisionRecord , DecisionStore , PendingDecision } 
- **Public Functions & Signatures**:
  ```rust
  fn cleanup_stale_multis () -> usize
  ```

### `src/modules/media/audio/cli.rs` (Role: cli, Lines: 236)
- **Responsibility**: Core cli logic in src/modules/media/audio/cli.rs
- **Imports**: use anyhow :: { Context , Result } , use clap :: Subcommand , use colored :: Colorize , use std :: process :: Command , use super :: { find_dubstrip_bin , strip_queue } 
- **Types & Enums**:
  ```rust
  pub enum AudioSubcommand
  ```
- **Public Functions & Signatures**:
  ```rust
  fn handle_cli (sub : AudioSubcommand) -> Result < () >
  ```

### `src/modules/media/audio/decisions.rs` (Role: general, Lines: 229)
- **Responsibility**: Core general logic in src/modules/media/audio/decisions.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use std :: path :: { Path , PathBuf } , use std :: { fs , time } 
- **Types & Enums**:
  ```rust
  pub struct PendingDecision
  pub struct DecisionRecord
  pub struct DecisionStore
  ```
- **Public Functions & Signatures**:
  ```rust
  fn now_secs () -> u64
  fn load () -> Result < DecisionStore >
  fn save (store : & DecisionStore) -> Result < () >
  fn decision_key (name : & str) -> String
  fn short_id (key : & str) -> String
  fn days_pending (entry : & PendingDecision) -> u64
  fn days_left (entry : & PendingDecision) -> u64
  fn find_history < 'a > (store : & 'a DecisionStore , id : & str) -> Option < & 'a DecisionRecord >
  fn locate_media_path (path : & Path) -> Option < PathBuf >
  ```

### `src/modules/media/audio/pending_timer.rs` (Role: general, Lines: 92)
- **Responsibility**: Core general logic in src/modules/media/audio/pending_timer.rs
- **Imports**: use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_pending_timer (home : & str) -> Result < () >
  fn is_timer_active () -> bool
  ```

### `src/modules/media/audio/remux.rs` (Role: general, Lines: 201)
- **Responsibility**: Core general logic in src/modules/media/audio/remux.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: path :: { Path , PathBuf } , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn apply_language (multi_path : & Path , language : & str) -> Result < PathBuf >
  ```

### `src/modules/media/audio/retry_timer.rs` (Role: general, Lines: 87)
- **Responsibility**: Core general logic in src/modules/media/audio/retry_timer.rs
- **Imports**: use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_retry_timer (home : & str) -> Result < () >
  fn is_timer_active () -> bool
  ```

### `src/modules/media/audio/strip.rs` (Role: general, Lines: 350)
- **Responsibility**: Core general logic in src/modules/media/audio/strip.rs
- **Imports**: use colored :: Colorize , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use super :: super :: probe :: { self , MediaProbe } , use super :: { approval , decisions , StripOutcome } 
- **Public Functions & Signatures**:
  ```rust
  fn strip_and_preserve (bin : & Path , path : & Path , preserve_multi : bool) -> StripOutcome
  fn stage_language_decision (stripped_path : & Path , multi_path : & Path)
  ```

### `src/modules/media/audio/strip_queue.rs` (Role: general, Lines: 162)
- **Responsibility**: Core general logic in src/modules/media/audio/strip_queue.rs
- **Imports**: use anyhow :: { Context , Result } , use colored :: Colorize , use serde :: { Deserialize , Serialize } , use std :: path :: { Path , PathBuf } , use std :: { fs , time } 
- **Types & Enums**:
  ```rust
  pub struct QueueEntry
  ```
- **Public Functions & Signatures**:
  ```rust
  fn enqueue (path : & Path , preserve_multi : bool)
  fn process_queue (dubstrip_bin : & Path) -> Result < super :: AudioStripSummary >
  ```

### `src/modules/media/audio/subtitles.rs` (Role: general, Lines: 315)
- **Responsibility**: Core general logic in src/modules/media/audio/subtitles.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: Deserialize , use std :: path :: Path , use std :: process :: Command 
- **Types & Enums**:
  ```rust
  pub struct SubtitlePlan
  ```
- **Public Functions & Signatures**:
  ```rust
  fn needs_strip (& self) -> bool
  fn is_kept_subtitle_language (tag : Option < & str >) -> bool
  fn parse_subtitle_plan (raw_json : & [u8]) -> Option < SubtitlePlan >
  fn probe_subtitle_plan (path : & Path) -> Option < SubtitlePlan >
  fn strip_unwanted_subtitles (path : & Path) -> Result < bool >
  ```

### `src/modules/media/audio/tests.rs` (Role: general, Lines: 45)
- **Responsibility**: Core general logic in src/modules/media/audio/tests.rs
- **Imports**: use super :: * 

### `src/modules/media/audio.rs` (Role: general, Lines: 191)
- **Responsibility**: Core general logic in src/modules/media/audio.rs
- **Imports**: pub use cli :: { handle_cli , AudioSubcommand } , use colored :: Colorize , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub enum StripOutcome
  pub struct AudioStripSummary
  ```
- **Public Functions & Signatures**:
  ```rust
  fn find_dubstrip_bin () -> Option < PathBuf >
  fn is_empty (& self) -> bool
  fn record (& mut self , outcome : & StripOutcome)
  fn merge (& mut self , other : & Self)
  fn render_html_line (& self) -> Option < String >
  fn reclaimed_display (& self) -> String
  fn strip_audio_auto (path : & Path , preserve_multi : bool) -> StripOutcome
  ```

### `src/modules/media/config.rs` (Role: general, Lines: 78)
- **Responsibility**: Core general logic in src/modules/media/config.rs
- **Imports**: use anyhow :: Result , use colored :: Colorize , use std :: io :: { self , BufRead , Write } , use crate :: notify :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn get_or_prompt_gemini_key (interactive : bool) -> Option < String >
  fn get_gemini_model () -> String
  fn is_ai_enabled () -> bool
  ```

### `src/modules/media/disk.rs` (Role: general, Lines: 138)
- **Responsibility**: Core general logic in src/modules/media/disk.rs
- **Imports**: use anyhow :: { bail , Result } , use std :: ffi :: CString , use std :: path :: Path 
- **Types & Enums**:
  ```rust
  pub struct DiskUsage
  ```
- **Public Functions & Signatures**:
  ```rust
  fn get_disk_usage (path : & Path) -> Result < DiskUsage >
  fn should_prune (usage : DiskUsage , threshold_pct : u8) -> bool
  fn compute_bytes_to_free (usage : DiskUsage , target_pct : u8) -> u64
  fn format_bytes (bytes : u64) -> String
  ```

### `src/modules/media/heuristic/tests.rs` (Role: general, Lines: 115)
- **Responsibility**: Core general logic in src/modules/media/heuristic/tests.rs
- **Imports**: use super :: * 

### `src/modules/media/heuristic.rs` (Role: general, Lines: 369)
- **Responsibility**: Core general logic in src/modules/media/heuristic.rs
- **Imports**: use super :: { ClassificationEngine , MediaInfo , MediaType } , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn classify_media_heuristic (raw_name : & str) -> MediaInfo
  ```

### `src/modules/media/interactive/events.rs` (Role: general, Lines: 342)
- **Responsibility**: Core general logic in src/modules/media/interactive/events.rs
- **Imports**: use crossterm :: event :: KeyCode , use super :: ui :: files_view :: handle_files_key , use super :: ui :: trash_view :: handle_trash_key , use super :: { trash , AppState , MediaItem , TransferDirection , ViewMode } , use crate :: modules :: media :: disk 
- **Public Functions & Signatures**:
  ```rust
  fn handle_key (code : KeyCode , state : & mut AppState) -> Option < bool >
  ```

### `src/modules/media/interactive/selection.rs` (Role: general, Lines: 335)
- **Responsibility**: Core general logic in src/modules/media/interactive/selection.rs
- **Imports**: use super :: { AppState , MediaFile , MediaItem , TransferDirection } , use crate :: modules :: media :: disk , use crate :: modules :: media :: transfer :: MediaSeason , use std :: path :: PathBuf 
- **Public Functions & Signatures**:
  ```rust
  fn toggle_main_item (state : & mut AppState , real_idx : usize)
  fn toggle_file (state : & mut AppState , item_idx : usize , season_idx : Option < usize > , file_idx : usize ,)
  fn select_all_files (state : & mut AppState , item_idx : usize , season_idx : Option < usize >)
  fn clear_all_files (state : & mut AppState , item_idx : usize , season_idx : Option < usize >)
  fn collect_transfer_items (state : & AppState) -> Vec < MediaItem >
  ```

### `src/modules/media/interactive/trash.rs` (Role: general, Lines: 262)
- **Responsibility**: Core general logic in src/modules/media/interactive/trash.rs
- **Imports**: use crossterm :: event :: KeyCode , use std :: path :: PathBuf , use super :: { AppState , MediaItem , TransferDirection , ViewMode } , use crate :: modules :: media :: trash :: { self , TrashEntry , TrashKind } , use crate :: tui :: actions :: helpers :: with_timeout 
- **Types & Enums**:
  ```rust
  pub enum PendingAction
  pub struct ConfirmState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn request_from_current (state : & mut AppState)
  fn request_restore (state : & mut AppState)
  fn request_purge (state : & mut AppState)
  fn handle_modal_key (code : KeyCode , state : & mut AppState) -> Option < bool >
  ```

### `src/modules/media/interactive/ui/files_view.rs` (Role: tui, Lines: 339)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/files_view.rs
- **Imports**: use crossterm :: event :: KeyCode , use ratatui :: { layout :: { Alignment , Constraint , Direction , Layout , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Paragraph } , Frame , } , use super :: truncate_str , use crate :: modules :: media :: disk , use crate :: modules :: media :: interactive :: { selection , trash , AppState , ViewMode } , use crate :: modules :: media :: transfer :: { MediaFile , SyncStatus , TransferDirection } 
- **Public Functions & Signatures**:
  ```rust
  fn render_files_ui (f : & mut Frame , state : & AppState , item_idx : usize , season_idx : Option < usize > , cursor : usize ,)
  fn handle_files_key (code : KeyCode , state : & mut AppState , item_idx : usize , season_idx : Option < usize > , cursor : usize ,) -> Option < bool >
  ```

### `src/modules/media/interactive/ui/footer.rs` (Role: tui, Lines: 30)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/footer.rs
- **Imports**: use ratatui :: { layout :: { Alignment , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Paragraph } , Frame , } 
- **Public Functions & Signatures**:
  ```rust
  fn render_footer (f : & mut Frame , area : Rect , shortcuts : & [(& str , & str)])
  ```

### `src/modules/media/interactive/ui/main_view.rs` (Role: tui, Lines: 383)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/main_view.rs
- **Imports**: use ratatui :: { layout :: { Alignment , Constraint , Direction , Layout , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Paragraph } , Frame , } , use super :: truncate_str , use crate :: modules :: media :: disk , use crate :: modules :: media :: interactive :: AppState , use crate :: modules :: media :: transfer :: { MediaCategory , MediaItem , TransferDirection } 
- **Public Functions & Signatures**:
  ```rust
  fn render_main_ui (f : & mut Frame , state : & AppState)
  ```

### `src/modules/media/interactive/ui/marquee.rs` (Role: tui, Lines: 83)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/marquee.rs
- **Public Functions & Signatures**:
  ```rust
  fn marquee_slice (text : & str , width : usize , tick : usize) -> String
  ```

### `src/modules/media/interactive/ui/sub_view.rs` (Role: tui, Lines: 311)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/sub_view.rs
- **Imports**: use ratatui :: { layout :: { Alignment , Constraint , Direction , Layout , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Paragraph } , Frame , } , use super :: truncate_str , use crate :: modules :: media :: disk , use crate :: modules :: media :: interactive :: AppState , use crate :: modules :: media :: transfer :: { MediaItem , MediaSeason , TransferDirection } 
- **Public Functions & Signatures**:
  ```rust
  fn render_subview_ui (f : & mut Frame , state : & AppState , item_idx : usize , cursor : usize)
  ```

### `src/modules/media/interactive/ui/trash_view/tests.rs` (Role: tui, Lines: 69)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/trash_view/tests.rs
- **Imports**: use super :: { build_trash_header_line , build_trash_line , trash_title_width } , use crate :: modules :: media :: trash :: entry :: { now_secs , TrashOrigin } , use crate :: modules :: media :: trash :: { TrashEntry , TrashKind } , use ratatui :: text :: Line , use std :: path :: PathBuf 

### `src/modules/media/interactive/ui/trash_view.rs` (Role: tui, Lines: 348)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui/trash_view.rs
- **Imports**: use crossterm :: event :: KeyCode , use ratatui :: { layout :: { Alignment , Constraint , Direction , Layout , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Clear , Paragraph } , Frame , } , use super :: marquee :: marquee_slice , use super :: truncate_str , use crate :: modules :: media :: disk , use crate :: modules :: media :: interactive :: { trash , AppState , ConfirmState } , use crate :: modules :: media :: trash :: TrashEntry 
- **Public Functions & Signatures**:
  ```rust
  fn render_trash_ui (f : & mut Frame , state : & AppState)
  fn render_modal (f : & mut Frame , modal : & ConfirmState)
  fn handle_trash_key (code : KeyCode , state : & mut AppState) -> Option < bool >
  ```

### `src/modules/media/interactive/ui.rs` (Role: tui, Lines: 136)
- **Responsibility**: Core tui logic in src/modules/media/interactive/ui.rs
- **Imports**: use ratatui :: { layout :: { Margin , Rect } , style :: { Color , Style } , widgets :: { Scrollbar , ScrollbarOrientation , ScrollbarState } , Frame , } , use super :: { AppState , ViewMode } , pub use files_view :: render_files_ui , pub use main_view :: render_main_ui , pub use sub_view :: render_subview_ui , pub use trash_view :: { render_modal , render_trash_ui } 
- **Public Functions & Signatures**:
  ```rust
  fn render_ui (f : & mut Frame , state : & AppState)
  fn active_warning (state : & AppState) -> Option < (& 'static str , & str) >
  fn render_scrollbar (f : & mut Frame , area : Rect , content_len : usize , viewport_len : usize , offset : usize ,)
  fn truncate_str (s : & str , max_chars : usize) -> String
  ```

### `src/modules/media/interactive.rs` (Role: general, Lines: 354)
- **Responsibility**: Core general logic in src/modules/media/interactive.rs
- **Imports**: pub use trash :: ConfirmState , use anyhow :: Result , use crossterm :: { event :: { self , Event , KeyEventKind } , execute , terminal :: { disable_raw_mode , enable_raw_mode , EnterAlternateScreen , LeaveAlternateScreen } , } , use ratatui :: { backend :: CrosstermBackend , Terminal } , use std :: io , use std :: path :: PathBuf , use std :: time :: { Duration , Instant } , use super :: disk :: DiskUsage , use super :: transfer :: { MediaCategory , MediaFile , MediaItem , TransferDirection } 
- **Types & Enums**:
  ```rust
  pub enum ItemFilter
  pub enum ViewMode
  pub struct MediaManagerInput
  pub struct AppState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn next (self) -> Self
  fn label (self) -> & 'static str
  fn matches (self , cat : MediaCategory) -> bool
  fn new (input : MediaManagerInput) -> Self
  fn refresh_after_mutation (& mut self)
  fn current_items (& self) -> & [MediaItem]
  fn current_items_mut (& mut self) -> & mut [MediaItem]
  fn is_selected (& self , idx : usize) -> bool
  fn current_selected (& mut self) -> & mut [bool]
  fn filtered_indices (& self) -> Vec < usize >
  fn total_selected_bytes (& self) -> u64
  fn total_needed_pull_bytes (& self) -> u64
  fn can_add_bytes (& self , additional_bytes : u64) -> bool
  fn remaining_free_bytes (& self) -> Option < u64 >
  fn reload_libraries (& mut self)
  fn toggle_main_item (& mut self , real_idx : usize)
  fn collect_transfer_items (& self) -> Vec < MediaItem >
  fn run_interactive_tui (input : MediaManagerInput ,) -> Result < Option < (TransferDirection , Vec < MediaItem >) > >
  ```

### `src/modules/media/library/tests.rs` (Role: general, Lines: 170)
- **Responsibility**: Core general logic in src/modules/media/library/tests.rs
- **Imports**: use super :: * 

### `src/modules/media/library.rs` (Role: general, Lines: 379)
- **Responsibility**: Core general logic in src/modules/media/library.rs
- **Imports**: use std :: fs , use std :: path :: { Path , PathBuf } , use super :: organizer :: pathing :: is_video_file , use crate :: notify :: client :: escape_html 
- **Types & Enums**:
  ```rust
  pub struct TitleEntry
  pub struct SectionStats
  pub struct LibraryReport
  ```
- **Public Functions & Signatures**:
  ```rust
  fn render_line (& self) -> String
  fn total_titles (& self) -> usize
  fn total_videos (& self) -> usize
  fn empty_folders (& self) -> Vec < & str >
  fn render_pages (& self) -> Vec < String >
  fn scan_library (base : & Path) -> LibraryReport
  ```

### `src/modules/media/multi_clean/events.rs` (Role: general, Lines: 140)
- **Responsibility**: Core general logic in src/modules/media/multi_clean/events.rs
- **Imports**: use crossterm :: event :: KeyCode , use super :: { AppState , ViewMode } , use crate :: modules :: media :: probe 
- **Public Functions & Signatures**:
  ```rust
  fn handle_key (code : KeyCode , state : & mut AppState) -> Option < bool >
  ```

### `src/modules/media/multi_clean/execute.rs` (Role: general, Lines: 304)
- **Responsibility**: Core general logic in src/modules/media/multi_clean/execute.rs
- **Imports**: use anyhow :: Result , use colored :: Colorize , use std :: collections :: HashSet , use std :: fs , use std :: io :: Write , use std :: path :: Path , use std :: process :: Command , use super :: model :: { MultiFile , Origin } , use crate :: modules :: media :: audio :: decisions , use crate :: modules :: media :: disk :: format_bytes , use crate :: modules :: media :: trash :: { trash_local , trash_remote , TrashKind } 
- **Types & Enums**:
  ```rust
  pub struct DeleteReport
  ```
- **Public Functions & Signatures**:
  ```rust
  fn execute_deletions (selected : & [& MultiFile] , permanent : bool , dry_run : bool , home : & Path ,) -> DeleteReport
  fn print_report (report : & DeleteReport , permanent : bool)
  ```

### `src/modules/media/multi_clean/model.rs` (Role: general, Lines: 275)
- **Responsibility**: Core general logic in src/modules/media/multi_clean/model.rs
- **Imports**: use std :: path :: PathBuf , use crate :: modules :: media :: transfer :: MediaCategory 
- **Types & Enums**:
  ```rust
  pub enum Origin
  pub enum OrigStatus
  pub enum MultiScope
  pub enum StatusFilter
  pub struct SiblingInfo
  pub struct MultiFile
  pub struct MultiGroup
  pub struct GroupSummary
  ```
- **Public Functions & Signatures**:
  ```rust
  fn badge (self) -> & 'static str
  fn label (self) -> & 'static str
  fn next (self) -> Self
  fn label (self) -> & 'static str
  fn includes (self , origin : Origin) -> bool
  fn next (self) -> Self
  fn label (self) -> & 'static str
  fn matches (self , status : OrigStatus) -> bool
  fn matching_sibling_summary (& self) -> String
  fn hint_label (& self) -> Option < String >
  fn origin_badge (& self) -> & 'static str
  fn checkbox (& self) -> & 'static str
  fn summarize_group (group : & MultiGroup , files : & [MultiFile] , scope : MultiScope , filter : StatusFilter ,) -> GroupSummary
  ```

### `src/modules/media/multi_clean/scan/tests.rs` (Role: general, Lines: 119)
- **Responsibility**: Core general logic in src/modules/media/multi_clean/scan/tests.rs
- **Imports**: use super :: * 

### `src/modules/media/multi_clean/scan.rs` (Role: general, Lines: 338)
- **Responsibility**: Core general logic in src/modules/media/multi_clean/scan.rs
- **Imports**: use serde :: Deserialize , use std :: collections :: { BTreeMap , HashMap } , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use super :: model :: { MultiFile , MultiGroup , OrigStatus , Origin , SiblingInfo } , use crate :: modules :: media :: audio :: assign :: language_tag_of , use crate :: modules :: media :: audio :: decisions , use crate :: modules :: media :: organizer :: find_videos_recursive , use crate :: modules :: media :: organizer :: pathing :: is_video_file , use crate :: modules :: media :: transfer :: cloud :: is_active_mount , use crate :: modules :: media :: transfer :: MediaCategory , use crate :: modules :: rclone :: describe_error 
- **Types & Enums**:
  ```rust
  pub struct ScanOutput
  ```
- **Public Functions & Signatures**:
  ```rust
  fn scan_all (home : & Path , include_local : bool , include_drive : bool) -> ScanOutput
  ```

### `src/modules/media/multi_clean/ui/modal.rs` (Role: tui, Lines: 109)
- **Responsibility**: Core tui logic in src/modules/media/multi_clean/ui/modal.rs
- **Imports**: use ratatui :: { layout :: Rect , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , Borders , Clear , Paragraph , Wrap } , Frame , } , use super :: super :: model :: { MultiFile , OrigStatus } , use super :: super :: AppState , use crate :: modules :: media :: disk :: format_bytes , use crate :: modules :: media :: interactive :: ui :: truncate_str 
- **Public Functions & Signatures**:
  ```rust
  fn render_confirm_modal (f : & mut Frame , state : & AppState)
  ```

### `src/modules/media/multi_clean/ui.rs` (Role: tui, Lines: 336)
- **Responsibility**: Core tui logic in src/modules/media/multi_clean/ui.rs
- **Imports**: use ratatui :: { layout :: { Constraint , Direction , Layout , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , Borders , List , ListItem , Paragraph } , Frame , } , use std :: fmt :: Write as _ , use modal :: render_confirm_modal , use super :: model :: { summarize_group , MultiFile , OrigStatus , Origin } , use super :: { AppState , ViewMode } , use crate :: modules :: media :: disk :: format_bytes , use crate :: modules :: media :: interactive :: ui :: { render_scrollbar , truncate_str } 
- **Public Functions & Signatures**:
  ```rust
  fn render_ui (f : & mut Frame , state : & AppState)
  ```

### `src/modules/media/multi_clean.rs` (Role: general, Lines: 340)
- **Responsibility**: Core general logic in src/modules/media/multi_clean.rs
- **Imports**: use anyhow :: Result , use clap :: Args , use colored :: Colorize , use crossterm :: { event :: { self , Event , KeyEventKind } , execute , terminal :: { disable_raw_mode , enable_raw_mode , EnterAlternateScreen , LeaveAlternateScreen } , } , use ratatui :: { backend :: CrosstermBackend , Terminal } , use std :: io :: { self , IsTerminal } , use std :: path :: PathBuf , use model :: { summarize_group , MultiFile , MultiGroup , MultiScope , OrigStatus , Origin , StatusFilter } 
- **Types & Enums**:
  ```rust
  pub struct MultiSourceFlags
  pub struct MultiArgs
  pub enum ViewMode
  pub struct AppState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn visible_group_indices (& self) -> Vec < usize >
  fn visible_file_indices (& self , group_idx : usize) -> Vec < usize >
  fn clamp_cursor (& mut self)
  fn toggle_group (& mut self , group_idx : usize)
  fn select_all_safe (& mut self)
  fn select_all_safe_in_group (& mut self , group_idx : usize)
  fn clear_selection (& mut self)
  fn open_confirm_if_selected (& mut self)
  fn rescan (& mut self)
  fn selected_totals (& self) -> (usize , u64 , usize , u64)
  fn handle_cli (args : & MultiArgs) -> Result < () >
  ```

### `src/modules/media/organizer/cleanup.rs` (Role: general, Lines: 387)
- **Responsibility**: Core general logic in src/modules/media/organizer/cleanup.rs
- **Imports**: use std :: collections :: HashSet , use std :: fs , use std :: path :: { Path , PathBuf } , use super :: junk :: is_skippable_extra_name , use crate :: modules :: media :: organizer :: find_videos_recursive , use crate :: modules :: torrent :: api :: TorrentInfo 
- **Types & Enums**:
  ```rust
  pub struct ZombieReport
  ```
- **Public Functions & Signatures**:
  ```rust
  fn resolve_torrent_source (torrent : & TorrentInfo , default_dl : & Path) -> PathBuf
  fn cleanup_torrent_source (source : & Path , default_dl : & Path)
  fn has_unorganized_videos (dir : & Path) -> bool
  fn sweep_incomplete_orphans (incomplete_dir : & Path , active : & [TorrentInfo] , dry_run : bool ,) -> ZombieReport
  ```

### `src/modules/media/organizer/cli.rs` (Role: cli, Lines: 192)
- **Responsibility**: Core cli logic in src/modules/media/organizer/cli.rs
- **Imports**: use anyhow :: Result , use colored :: Colorize , use reqwest :: blocking :: Client , use std :: path :: Path , use super :: { organize_path , organize_torrent } , use crate :: modules :: media :: OrganizeResult , use crate :: modules :: torrent :: api :: { self , TorrentInfo } , use crate :: runner :: Runner 
- **Public Functions & Signatures**:
  ```rust
  fn run_organize_cli (target : & Path , dry_run : bool) -> Result < () >
  fn cleanup_matching_torrents (client : & Client , base_url : & str , organized_files : & [OrganizeResult] ,) -> usize
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  ```

### `src/modules/media/organizer/grouping.rs` (Role: general, Lines: 78)
- **Responsibility**: Core general logic in src/modules/media/organizer/grouping.rs
- **Imports**: use std :: collections :: BTreeMap , use std :: path :: { Path , PathBuf } 
- **Public Functions & Signatures**:
  ```rust
  fn is_structural_dir (name : & str) -> bool
  fn group_videos_by_series (target : & Path , files : Vec < PathBuf > ,) -> BTreeMap < PathBuf , Vec < PathBuf > >
  ```

### `src/modules/media/organizer/junk.rs` (Role: general, Lines: 244)
- **Responsibility**: Core general logic in src/modules/media/organizer/junk.rs
- **Imports**: use std :: path :: { Component , Path } , use crate :: modules :: media :: probe :: MediaProbe , use crate :: modules :: media :: { MediaInfo , MediaType } 
- **Public Functions & Signatures**:
  ```rust
  fn is_skippable_extra (info : & MediaInfo , raw_path : & str , probe : Option < & MediaProbe >) -> bool
  fn is_skippable_extra_name (path : & Path) -> bool
  ```

### `src/modules/media/organizer/pathing.rs` (Role: general, Lines: 372)
- **Responsibility**: Core general logic in src/modules/media/organizer/pathing.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: fs , use std :: path :: { Path , PathBuf } , use crate :: modules :: media :: { MediaInfo , MediaType } 
- **Public Functions & Signatures**:
  ```rust
  fn is_video_file (path : & Path) -> bool
  fn get_jellyfin_media_dir () -> PathBuf
  fn calculate_dest_dir (info : & MediaInfo) -> PathBuf
  fn resolve_exact_series_dir (parent_category : & Path , title : & str) -> PathBuf
  fn resolve_series_dir (parent_category : & Path , title : & str) -> PathBuf
  fn resolve_unique_dest_path (src : & Path , dest_dir : & Path , info : & MediaInfo , dry_run : bool ,) -> PathBuf
  fn perform_move (src : & Path , dst : & Path) -> Result < () >
  ```

### `src/modules/media/organizer/resolution.rs` (Role: general, Lines: 67)
- **Responsibility**: Core general logic in src/modules/media/organizer/resolution.rs
- **Imports**: use crate :: modules :: media :: probe :: normalize_resolution , use crate :: modules :: media :: MediaInfo 
- **Public Functions & Signatures**:
  ```rust
  fn apply_canonical_resolution (info : & mut MediaInfo)
  ```

### `src/modules/media/organizer/specials.rs` (Role: general, Lines: 148)
- **Responsibility**: Core general logic in src/modules/media/organizer/specials.rs
- **Imports**: use std :: path :: PathBuf , use super :: super :: probe :: MediaProbe , use super :: super :: MediaInfo 
- **Public Functions & Signatures**:
  ```rust
  fn assign_unique_special_numbers (classified : & mut [(PathBuf , MediaInfo , Option < MediaProbe >)])
  ```

### `src/modules/media/organizer/tests.rs` (Role: general, Lines: 177)
- **Responsibility**: Core general logic in src/modules/media/organizer/tests.rs
- **Imports**: use super :: * , use crate :: modules :: media :: ClassificationEngine 

### `src/modules/media/organizer.rs` (Role: general, Lines: 350)
- **Responsibility**: Core general logic in src/modules/media/organizer.rs
- **Imports**: pub use cleanup :: { cleanup_torrent_source , resolve_torrent_source } , pub use cli :: { run_organize_cli , setup } , use grouping :: group_videos_by_series , # [cfg (test)] pub use grouping :: is_structural_dir , use junk :: is_skippable_extra , pub use pathing :: { calculate_dest_dir , is_video_file , perform_move , resolve_unique_dest_path } , use specials :: assign_unique_special_numbers , use anyhow :: { Context , Result } , use colored :: Colorize , use reqwest :: blocking :: Client , use std :: fs , use std :: path :: { Path , PathBuf } , use super :: ai :: { classify_media_ai , classify_media_batch } , use super :: heuristic :: classify_media_heuristic , use super :: probe :: MediaProbe , use super :: { MediaType , OrganizeResult } , use crate :: modules :: torrent :: api :: TorrentInfo , use std :: collections :: HashMap 
- **Public Functions & Signatures**:
  ```rust
  fn execute_file_organize (file_path : & Path , media_info : super :: MediaInfo , probe : Option < & MediaProbe > , dry_run : bool ,) -> Result < OrganizeResult >
  fn organize_path (target : & Path , client : & Client , api_key : Option < & str > , dry_run : bool ,) -> Result < Vec < OrganizeResult > >
  fn find_videos_recursive (dir : & Path , list : & mut Vec < PathBuf >) -> Result < () >
  fn organize_torrent (torrent : & TorrentInfo , client : & Client , api_key : Option < & str > , dry_run : bool ,) -> Result < Vec < OrganizeResult > >
  fn organize_completed_torrent (client : & Client , torrent : & TorrentInfo , api_key : Option < & str > ,) -> Result < Option < OrganizeResult > >
  ```

### `src/modules/media/probe/tests.rs` (Role: general, Lines: 225)
- **Responsibility**: Core general logic in src/modules/media/probe/tests.rs
- **Imports**: use super :: * 

### `src/modules/media/probe.rs` (Role: general, Lines: 296)
- **Responsibility**: Core general logic in src/modules/media/probe.rs
- **Imports**: use serde :: Deserialize , use std :: path :: Path , use std :: process :: Command 
- **Types & Enums**:
  ```rust
  pub struct MediaProbe
  ```
- **Public Functions & Signatures**:
  ```rust
  fn probe_media_file (path : & Path) -> Option < MediaProbe >
  fn parse_ffprobe_json (raw_json : & [u8]) -> Option < MediaProbe >
  fn normalize_resolution (raw : & str) -> String
  fn is_resolution_label (value : & str) -> bool
  fn map_language_code (code : & str) -> String
  fn needs_language_decision (probe : & MediaProbe) -> bool
  ```

### `src/modules/media/prune_timer.rs` (Role: general, Lines: 114)
- **Responsibility**: Core general logic in src/modules/media/prune_timer.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_prune_timer (home : & str , threshold : u8 , target : u8) -> Result < () >
  fn disable_prune_timer () -> Result < () >
  fn is_timer_active () -> bool
  ```

### `src/modules/media/pruner/execute.rs` (Role: general, Lines: 193)
- **Responsibility**: Core general logic in src/modules/media/pruner/execute.rs
- **Imports**: use colored :: Colorize , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use super :: { remap_category , PruneCandidate , PruneOptions , COLD_ARCHIVE_DEST } , use crate :: modules :: media :: disk , use crate :: notify :: client :: format_card , use crate :: notify :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn process_candidates (candidates : & [PruneCandidate] , target_bytes : u64 , opts : PruneOptions , base : & Path ,)
  fn send_prune_alert (names : & [String] , freed_bytes : u64)
  fn send_prune_failure_alert (item_name : & str , error_detail : & str)
  fn extract_error_detail (stderr : & [u8]) -> (String , String)
  ```

### `src/modules/media/pruner/scan.rs` (Role: general, Lines: 88)
- **Responsibility**: Core general logic in src/modules/media/pruner/scan.rs
- **Imports**: use anyhow :: Result , use std :: fs , use std :: path :: Path , use std :: time :: { Duration , SystemTime } , use super :: PruneCandidate 
- **Public Functions & Signatures**:
  ```rust
  fn scan_media_candidates (base : & Path) -> Result < Vec < PruneCandidate > >
  fn tag_watched_status (candidates : & mut [PruneCandidate])
  ```

### `src/modules/media/pruner.rs` (Role: general, Lines: 252)
- **Responsibility**: Core general logic in src/modules/media/pruner.rs
- **Imports**: use anyhow :: Result , use colored :: Colorize , use std :: path :: { Path , PathBuf } , use std :: time :: SystemTime , use super :: disk :: { self , DiskUsage } 
- **Types & Enums**:
  ```rust
  pub struct PruneOptions
  pub struct PruneCandidate
  ```
- **Public Functions & Signatures**:
  ```rust
  fn remap_category (rel : & Path) -> PathBuf
  fn run_prune (opts : PruneOptions) -> Result < () >
  fn handle_bot_prune () -> Result < String >
  fn sort_candidates (candidates : & mut [PruneCandidate])
  ```

### `src/modules/media/status.rs` (Role: general, Lines: 78)
- **Responsibility**: Core general logic in src/modules/media/status.rs
- **Imports**: use colored :: Colorize , use std :: path :: Path , use std :: process :: Command , use super :: disk :: { self , DiskUsage } 
- **Public Functions & Signatures**:
  ```rust
  fn show_storage_status ()
  ```

### `src/modules/media/sync.rs` (Role: general, Lines: 232)
- **Responsibility**: Core general logic in src/modules/media/sync.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command , use std :: time :: Instant , use crate :: modules :: rclone , use crate :: notify :: client :: format_card , use crate :: notify :: TelegramConfig , use crate :: runner :: format_duration 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_sync_timer (home : & str) -> Result < () >
  fn is_timer_active () -> bool
  fn resolve_remote_category (folder_name : & str) -> String
  fn run_media_sync () -> Result < () >
  ```

### `src/modules/media/transfer/cache.rs` (Role: general, Lines: 317)
- **Responsibility**: Core general logic in src/modules/media/transfer/cache.rs
- **Imports**: use anyhow :: Result , use serde :: { Deserialize , Serialize } , use std :: collections :: HashMap , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: time :: UNIX_EPOCH , use super :: scan :: collect_dir_files , use super :: { MediaCategory , MediaFile , MediaSeason , SyncStatus } 
- **Types & Enums**:
  ```rust
  pub struct CachedSeason
  pub struct CachedItem
  pub struct MediaScanCache
  ```
- **Public Functions & Signatures**:
  ```rust
  fn path_mtime_secs (path : & Path) -> u64
  fn cache_file_path (home : & Path) -> PathBuf
  fn load_cache (home : & Path) -> MediaScanCache
  fn save (& self , home : & Path) -> Result < () >
  fn invalidate (home : & Path) -> Result < () >
  fn get_or_scan_movie (& mut self , path : & Path , title : & str , cat : MediaCategory , is_local : bool ,) -> (Vec < MediaFile > , u64)
  fn get_or_scan_seasons (& mut self , dir_path : & Path , remote_base : & str , is_local : bool , cat : MediaCategory , show_title : & str ,) -> Vec < MediaSeason >
  ```

### `src/modules/media/transfer/cloud/rclone.rs` (Role: general, Lines: 231)
- **Responsibility**: Core general logic in src/modules/media/transfer/cloud/rclone.rs
- **Imports**: use std :: collections :: BTreeMap , use std :: process :: Command , use serde :: Deserialize , use super :: super :: { MediaCategory , MediaFile , MediaItem , MediaSeason , SyncStatus } 

### `src/modules/media/transfer/cloud.rs` (Role: general, Lines: 230)
- **Responsibility**: Core general logic in src/modules/media/transfer/cloud.rs
- **Imports**: use std :: collections :: HashSet , use std :: fs , use std :: path :: Path , use std :: process :: Command , use super :: cache :: MediaScanCache , use super :: { MediaCategory , MediaItem , SyncStatus } , use crate :: modules :: rclone :: describe_error 
- **Types & Enums**:
  ```rust
  pub struct RemoteScan
  ```
- **Public Functions & Signatures**:
  ```rust
  fn scan_remote_media (home : & Path , cache : & mut MediaScanCache) -> RemoteScan
  fn is_active_mount (path : & Path) -> bool
  ```

### `src/modules/media/transfer/execute.rs` (Role: general, Lines: 266)
- **Responsibility**: Core general logic in src/modules/media/transfer/execute.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: io :: { self , Write } , use std :: path :: Path , use std :: process :: { Command , ExitStatus } , use std :: time :: Duration , use super :: { notify , MediaItem , TransferDirection } , use crate :: modules :: media :: disk , use crate :: runner :: format_duration 
- **Public Functions & Signatures**:
  ```rust
  fn confirm_transfer (dir : TransferDirection , items : & [MediaItem]) -> bool
  fn execute_transfer (dir : TransferDirection , items : & [MediaItem] , home : & Path) -> Result < () >
  ```

### `src/modules/media/transfer/notify.rs` (Role: general, Lines: 200)
- **Responsibility**: Core general logic in src/modules/media/transfer/notify.rs
- **Imports**: use std :: time :: Duration , use super :: { MediaCategory , MediaItem , TransferDirection } , use crate :: modules :: media :: disk , use crate :: notify :: client :: { escape_html , send_alert } , use crate :: notify :: style , use crate :: notify :: TelegramConfig , use crate :: runner :: format_duration 
- **Public Functions & Signatures**:
  ```rust
  fn format_transfer_rate (bytes : u64 , duration : Duration) -> String
  fn send_item_notification (dir : TransferDirection , item : & MediaItem , index : usize , total_count : usize , duration : Duration ,)
  fn send_batch_initiated_notification (dir : TransferDirection , items : & [MediaItem] , total_bytes : u64 ,)
  fn send_batch_completed_notification (dir : TransferDirection , timings : & [(& MediaItem , Duration)] , total_bytes : u64 , total_duration : Duration ,)
  ```

### `src/modules/media/transfer/scan/tests.rs` (Role: general, Lines: 93)
- **Responsibility**: Core general logic in src/modules/media/transfer/scan/tests.rs
- **Imports**: use super :: * 

### `src/modules/media/transfer/scan.rs` (Role: general, Lines: 215)
- **Responsibility**: Core general logic in src/modules/media/transfer/scan.rs
- **Imports**: use std :: collections :: HashSet , use std :: fs , use std :: path :: Path , use super :: cache :: MediaScanCache , use super :: { MediaCategory , MediaFile , MediaItem , SyncStatus } 
- **Types & Enums**:
  ```rust
  pub struct LibraryScan
  ```
- **Public Functions & Signatures**:
  ```rust
  fn collect_dir_files (path : & Path , rel_prefix : & str) -> Vec < MediaFile >
  fn scan_libraries (home : & Path) -> LibraryScan
  fn rescan_libraries (home : & Path) -> LibraryScan
  fn scan_local_media (home : & Path , cache : & mut MediaScanCache) -> Vec < MediaItem >
  ```

### `src/modules/media/transfer/sync_status.rs` (Role: general, Lines: 358)
- **Responsibility**: Core general logic in src/modules/media/transfer/sync_status.rs
- **Imports**: use serde :: { Deserialize , Serialize } , use std :: collections :: HashMap , use super :: { MediaCategory , MediaItem , MediaSeason } 
- **Types & Enums**:
  ```rust
  pub struct MediaFile
  pub struct SyncStatus
  ```
- **Public Functions & Signatures**:
  ```rust
  fn is_all_in_other (& self) -> bool
  fn is_partial (& self) -> bool
  fn from_files (files : & [MediaFile]) -> Self
  fn combine (statuses : impl IntoIterator < Item = SyncStatus >) -> Self
  fn cross_reference_libraries (local : & mut [MediaItem] , remote : & mut [MediaItem])
  ```

### `src/modules/media/transfer.rs` (Role: general, Lines: 161)
- **Responsibility**: Core general logic in src/modules/media/transfer.rs
- **Imports**: pub use execute :: { confirm_transfer , execute_transfer } , pub use scan :: { rescan_libraries , scan_libraries } , pub use sync_status :: { cross_reference_libraries , MediaFile , SyncStatus } , use serde :: { Deserialize , Serialize } , use std :: path :: PathBuf 
- **Types & Enums**:
  ```rust
  pub enum TransferDirection
  pub enum MediaCategory
  pub struct MediaSeason
  pub struct MediaItem
  ```
- **Public Functions & Signatures**:
  ```rust
  fn as_str (self) -> & 'static str
  fn has_seasons (& self) -> bool
  fn selected_seasons_count (& self) -> usize
  fn selected_bytes (& self , is_item_selected : bool) -> u64
  fn selected_needed_bytes (& self , is_item_selected : bool) -> u64
  fn are_all_seasons_selected (& self) -> bool
  fn are_some_seasons_selected (& self) -> bool
  ```

### `src/modules/media/trash/entry.rs` (Role: general, Lines: 190)
- **Responsibility**: Core general logic in src/modules/media/trash/entry.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: time :: { SystemTime , UNIX_EPOCH } 
- **Types & Enums**:
  ```rust
  pub enum TrashKind
  pub enum TrashOrigin
  pub struct TrashEntry
  ```
- **Public Functions & Signatures**:
  ```rust
  fn label (self) -> & 'static str
  fn label (self) -> & 'static str
  fn expires_at (& self) -> u64
  fn days_left (& self) -> u64
  fn is_expired (& self) -> bool
  fn now_secs () -> u64
  fn manifest_path () -> PathBuf
  fn load_entries () -> Vec < TrashEntry >
  fn save_entries (entries : & [TrashEntry]) -> Result < () >
  fn push_entry (entry : & TrashEntry) -> Result < () >
  fn remove_entry (id : & str) -> Result < () >
  fn local_trash_root (home : & Path) -> PathBuf
  ```

### `src/modules/media/trash/ops.rs` (Role: general, Lines: 355)
- **Responsibility**: Core general logic in src/modules/media/trash/ops.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use std :: fs , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use super :: entry :: { load_entries , local_trash_root , now_secs , push_entry , remove_entry , save_entries , TrashEntry , TrashKind , TrashOrigin , } 
- **Public Functions & Signatures**:
  ```rust
  fn list_all () -> Vec < TrashEntry >
  fn trash_local (path : & Path , kind : TrashKind , title : & str , home : & Path) -> Result < TrashEntry >
  fn trash_remote (remote_rel : & str , kind : TrashKind , title : & str , size_bytes : u64 ,) -> Result < TrashEntry >
  fn restore_entry (entry : & TrashEntry) -> Result < () >
  fn purge_entry (entry : & TrashEntry) -> Result < () >
  fn purge_expired () -> Result < usize >
  fn path_size (path : & Path) -> u64
  ```

### `src/modules/media/trash.rs` (Role: general, Lines: 12)
- **Responsibility**: Core general logic in src/modules/media/trash.rs
- **Imports**: pub use entry :: { TrashEntry , TrashKind } , pub use ops :: { list_all , purge_entry , purge_expired , restore_entry , trash_local , trash_remote } 

### `src/modules/media.rs` (Role: general, Lines: 246)
- **Responsibility**: Core general logic in src/modules/media.rs
- **Imports**: use colored :: Colorize , use serde :: { Deserialize , Serialize } , use std :: io :: IsTerminal , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub enum MediaType
  pub enum ClassificationEngine
  pub struct MediaInfo
  pub struct OrganizeResult
  ```
- **Public Functions & Signatures**:
  ```rust
  fn handle_media_cli (action : Option < & str >) -> anyhow :: Result < () >
  fn clean_empty_media_parents (path : & Path , media_base : & Path)
  fn ensure_category_keep_if_empty (category_dir : & Path)
  ```

### `src/modules/prompt.rs` (Role: general, Lines: 38)
- **Responsibility**: Core general logic in src/modules/prompt.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use std :: fs , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/rclone/install.rs` (Role: general, Lines: 50)
- **Responsibility**: Core general logic in src/modules/rclone/install.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use colored :: Colorize , use std :: fs , use std :: path :: Path 
- **Public Functions & Signatures**:
  ```rust
  fn install_rclone_binary (runner : & mut Runner) -> Result < () >
  fn install_fuse_support (runner : & mut Runner) -> Result < () >
  fn configure_fuse_allow_other (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/rclone/oauth.rs` (Role: general, Lines: 245)
- **Responsibility**: Core general logic in src/modules/rclone/oauth.rs
- **Imports**: use anyhow :: Result , use colored :: Colorize , use std :: io :: { self , BufRead , Write } , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn is_remote_configured () -> bool
  fn describe_error (raw : & str) -> String
  fn probe_remote () -> std :: result :: Result < () , String >
  fn ensure_remote_initialized ()
  fn prompt_and_configure_remote () -> Result < bool >
  ```

### `src/modules/rclone/service.rs` (Role: general, Lines: 134)
- **Responsibility**: Core general logic in src/modules/rclone/service.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: { Context , Result } , use colored :: Colorize , use std :: fs , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn deploy_systemd_service (runner : & Runner , home : & str) -> Result < () >
  fn enable_and_start_service (runner : & mut Runner) -> Result < () >
  fn is_service_active () -> bool
  fn is_path_mounted (path : & Path) -> bool
  fn print_quota_stats ()
  fn start_mount () -> Result < () >
  fn stop_mount () -> Result < () >
  ```

### `src/modules/rclone.rs` (Role: general, Lines: 175)
- **Responsibility**: Core general logic in src/modules/rclone.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: { Context , Result } , use clap :: Subcommand , use colored :: Colorize , use std :: fs , use std :: path :: { Path , PathBuf } , pub use oauth :: { describe_error , is_remote_configured , probe_remote } 
- **Types & Enums**:
  ```rust
  pub enum RcloneSubcommand
  ```
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  fn handle_cli (sub : RcloneSubcommand) -> Result < () >
  ```

### `src/modules/security.rs` (Role: general, Lines: 54)
- **Responsibility**: Core general logic in src/modules/security.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules/seedr.rs` (Role: general, Lines: 42)
- **Responsibility**: Core general logic in src/modules/seedr.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use colored :: Colorize , use std :: path :: Path , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  ```

### `src/modules/tailscale.rs` (Role: general, Lines: 148)
- **Responsibility**: Core general logic in src/modules/tailscale.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result , use colored :: Colorize , use std :: io :: { self , BufRead , Write } 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  ```

### `src/modules/timezone.rs` (Role: general, Lines: 314)
- **Responsibility**: Core general logic in src/modules/timezone.rs
- **Imports**: use crate :: notify :: TelegramConfig , use crate :: runner :: Runner , use anyhow :: { bail , Context , Result } , use clap :: { Args , ValueEnum } , use colored :: Colorize , use serde :: Deserialize , use std :: fs , use std :: io :: { self , BufRead , Write } , use std :: path :: Path , use std :: process :: Command , use std :: time :: Duration 
- **Types & Enums**:
  ```rust
  pub enum IpProvider
  pub struct TimezoneArgs
  ```
- **Public Functions & Signatures**:
  ```rust
  const fn name (self) -> & 'static str
  const fn endpoint (self) -> & 'static str
  fn detect_timezone (provider : Option < IpProvider >) -> Result < (String , & 'static str) >
  fn get_current_timezone () -> String
  fn is_valid_timezone (tz : & str) -> bool
  fn set_system_timezone (tz : & str , runner : & mut Runner) -> Result < () >
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  fn handle_cli (args : TimezoneArgs , runner : & mut Runner) -> Result < () >
  ```

### `src/modules/torrent/api.rs` (Role: api, Lines: 375)
- **Responsibility**: Core api logic in src/modules/torrent/api.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use reqwest :: blocking :: Client , use serde :: Deserialize 
- **Types & Enums**:
  ```rust
  pub struct TorrentInfo
  pub enum QbEnsure
  ```
- **Public Functions & Signatures**:
  ```rust
  fn is_completed (& self) -> bool
  fn get_torrents (client : & Client , base_url : & str , hash : Option < & str > ,) -> Result < Vec < TorrentInfo > >
  fn add_magnet (client : & Client , base_url : & str , magnet : & str) -> Result < () >
  fn ensure_torrent (client : & Client , base_url : & str , hash : & str , magnet : & str) -> QbEnsure
  fn add_torrent_file (client : & Client , base_url : & str , filename : & str , bytes : Vec < u8 > ,) -> Result < () >
  fn pause_all (client : & Client , base_url : & str) -> Result < () >
  fn resume_all (client : & Client , base_url : & str) -> Result < () >
  fn delete_torrent (client : & Client , base_url : & str , hash : & str , delete_files : bool ,) -> Result < () >
  fn get_torrent_info (hash : & str , base_url : & str) -> Option < TorrentInfo >
  fn get_torrent_size (hash : & str , base_url : & str) -> Option < u64 >
  ```

### `src/modules/torrent/cli.rs` (Role: cli, Lines: 179)
- **Responsibility**: Core cli logic in src/modules/torrent/cli.rs
- **Imports**: use crate :: modules :: torrent :: { api , dedup , queue , scheduler , seedr } , use crate :: notify :: TelegramConfig , use anyhow :: Result , use colored :: Colorize , use serde :: Serialize , use std :: time :: Duration 
- **Types & Enums**:
  ```rust
  pub struct MagnetResult
  ```
- **Public Functions & Signatures**:
  ```rust
  fn add_magnet_pipeline (target : & str , config : & TelegramConfig) -> Result < MagnetResult >
  fn handle_seedr_cli (target : & str) -> Result < () >
  ```

### `src/modules/torrent/dedup/tests.rs` (Role: general, Lines: 348)
- **Responsibility**: Core general logic in src/modules/torrent/dedup/tests.rs
- **Imports**: use super :: * , use std :: sync :: Mutex 

### `src/modules/torrent/dedup.rs` (Role: general, Lines: 337)
- **Responsibility**: Core general logic in src/modules/torrent/dedup.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: fs , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub enum Availability
  ```
- **Public Functions & Signatures**:
  ```rust
  fn parse_magnet (target : & str) -> (Option < String > , Option < String >)
  fn check_already_available (magnet_or_url : & str) -> Availability
  fn find_in_google_drive (local_path : & Path) -> Option < PathBuf >
  fn extract_rel_media_subpath (path : & Path) -> Option < PathBuf >
  fn restore_from_cloud (pairs : & [(PathBuf , PathBuf)]) -> Result < Vec < PathBuf > >
  ```

### `src/modules/torrent/history.rs` (Role: general, Lines: 210)
- **Responsibility**: Core general logic in src/modules/torrent/history.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use std :: collections :: HashMap , use std :: fs , use std :: hash :: { Hash , Hasher } , use std :: io :: { Read , Seek , SeekFrom } , use std :: path :: { Path , PathBuf } , use crate :: modules :: media :: MediaInfo 
- **Types & Enums**:
  ```rust
  pub struct TrackedFile
  pub struct HistoryRecord
  pub struct DownloadHistory
  ```
- **Public Functions & Signatures**:
  ```rust
  fn load_history () -> DownloadHistory
  fn compute_file_signature (path : & Path) -> Result < String >
  fn create_tracked_file (path : PathBuf , variant : & str) -> TrackedFile
  fn record_download_history (hash : Option < & str > , info : & MediaInfo , files : Vec < TrackedFile > ,) -> Result < () >
  fn heal_record_paths (hash : & str , pairs : & [(PathBuf , PathBuf)]) -> Result < () >
  ```

### `src/modules/torrent/notify.rs` (Role: general, Lines: 321)
- **Responsibility**: Core general logic in src/modules/torrent/notify.rs
- **Imports**: use anyhow :: { Context , Result } , use reqwest :: blocking :: Client , use std :: thread :: sleep , use std :: time :: Duration , use super :: api :: { self , TorrentInfo } , use super :: telegram :: TelegramConfig , use crate :: modules :: media :: OrganizeResult , use crate :: modules :: torrent :: cli :: MagnetResult , use crate :: modules :: torrent :: dedup , use crate :: notify :: client :: escape_html , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn execute (event : & str , hash : & str) -> Result < () >
  fn format_size (bytes : u64) -> String
  fn notify_magnet_queued (result : & MagnetResult , magnet : & str , config : & TelegramConfig)
  ```

### `src/modules/torrent/prefs.rs` (Role: general, Lines: 135)
- **Responsibility**: Core general logic in src/modules/torrent/prefs.rs
- **Imports**: use anyhow :: Result , use std :: fs , use std :: path :: Path , use super :: telegram 

### `src/modules/torrent/queue/tests.rs` (Role: general, Lines: 284)
- **Responsibility**: Core general logic in src/modules/torrent/queue/tests.rs
- **Imports**: use super :: * , use std :: sync :: Arc , use std :: thread 

### `src/modules/torrent/queue.rs` (Role: general, Lines: 324)
- **Responsibility**: Core general logic in src/modules/torrent/queue.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: { Deserialize , Serialize } , use std :: fs , use std :: os :: unix :: io :: AsRawFd , use std :: path :: { Path , PathBuf } , use std :: sync :: Mutex 
- **Types & Enums**:
  ```rust
  pub enum QueueState
  pub enum QueuePolicy
  pub struct QueueEntry
  pub struct SeedrQueue
  ```
- **Public Functions & Signatures**:
  ```rust
  fn parse (raw : & str) -> Self
  fn now_secs () -> u64
  fn enqueue (& mut self , hash : & str , magnet : & str , name : & str)
  fn has_active (& self) -> bool
  fn activate (& mut self , hash : & str) -> bool
  fn active_entry (& self) -> Option < & QueueEntry >
  fn demote_to_queued (& mut self , hash : & str) -> bool
  fn set_slow_since (& mut self , hash : & str , secs : u64) -> bool
  fn clear_slow_since (& mut self , hash : & str) -> bool
  fn promote_front (& mut self , hash : & str) -> bool
  fn finish (& mut self , hash : & str , state : QueueState) -> bool
  fn remove (& mut self , hash : & str) -> bool
  fn position (& self , hash : & str) -> usize
  fn pending_count (& self) -> usize
  fn prune_terminal (& mut self) -> usize
  fn is_tracked (& self , hash : & str) -> bool
  fn with_lock < T > (f : impl FnOnce () -> T) -> T
  fn load () -> SeedrQueue
  fn save (queue : & SeedrQueue) -> Result < () >
  ```

### `src/modules/torrent/report.rs` (Role: general, Lines: 188)
- **Responsibility**: Core general logic in src/modules/torrent/report.rs
- **Imports**: use super :: api :: TorrentInfo , use super :: notify :: format_size , use crate :: notify :: client :: escape_html , use crate :: notify :: style 
- **Public Functions & Signatures**:
  ```rust
  fn torrent_page_count (total : usize) -> usize
  fn clamp_torrent_page (page : usize , total : usize) -> usize
  fn format_status_report (torrents : & [TorrentInfo] , page : usize) -> String
  ```

### `src/modules/torrent/scheduler/preempt.rs` (Role: general, Lines: 167)
- **Responsibility**: Core general logic in src/modules/torrent/scheduler/preempt.rs
- **Imports**: use std :: path :: { Path , PathBuf } , use super :: super :: queue :: { self , QueueEntry , QueueState } , use super :: super :: { seedr , seedr_eviction , seedr_tasks } , use super :: { enrich_entry_name , hard_cap_bytes , start_entry_now } , use crate :: notify :: config :: TelegramConfig 
- **Types & Enums**:
  ```rust
  pub enum PreemptOutcome
  ```
- **Public Functions & Signatures**:
  ```rust
  fn preempt_and_start (hash : & str , config : & TelegramConfig) -> PreemptOutcome
  ```

### `src/modules/torrent/scheduler/tests.rs` (Role: general, Lines: 103)
- **Responsibility**: Core general logic in src/modules/torrent/scheduler/tests.rs
- **Imports**: use super :: * 

### `src/modules/torrent/scheduler.rs` (Role: general, Lines: 374)
- **Responsibility**: Core general logic in src/modules/torrent/scheduler.rs
- **Imports**: # [cfg (test)] pub (crate) use preempt :: demote_active_for_priority , pub (crate) use preempt :: { cancel_seedr_item , delete_seedr_cloud } , pub use preempt :: { preempt_and_start , PreemptOutcome } , use super :: api , use super :: queue :: { self , QueueEntry , QueuePolicy , QueueState } , use super :: seedr , use crate :: notify :: config :: TelegramConfig 
- **Types & Enums**:
  ```rust
  pub enum SubmitOutcome
  pub enum Promotion
  ```
- **Public Functions & Signatures**:
  ```rust
  fn pick_promotion (entries : & [QueueEntry] , policy : QueuePolicy , free_bytes : Option < u64 > , needed_bytes : Option < u64 > ,) -> Promotion
  fn submit (hash : & str , magnet : & str , name : & str , config : & TelegramConfig) -> SubmitOutcome
  fn handle_qb_completion (hash : & str , config : & TelegramConfig)
  fn handle_seedr_done (hash : & str , config : & TelegramConfig)
  fn handle_seedr_failure (hash : & str , config : & TelegramConfig)
  ```

### `src/modules/torrent/seedr/tests.rs` (Role: general, Lines: 48)
- **Responsibility**: Core general logic in src/modules/torrent/seedr/tests.rs
- **Imports**: use super :: * 

### `src/modules/torrent/seedr.rs` (Role: general, Lines: 386)
- **Responsibility**: Core general logic in src/modules/torrent/seedr.rs
- **Imports**: use anyhow :: { Context , Result } , use reqwest :: blocking :: Client , use std :: path :: { Path , PathBuf } , use std :: process :: { Command , Stdio } , use std :: time :: Duration , use super :: api , use super :: telegram :: TelegramConfig , pub use super :: seedr_tasks :: { format_seedr_tasks_section , get_active_seedr_tasks } 
- **Public Functions & Signatures**:
  ```rust
  fn extract_btih_hash (magnet : & str) -> Option < String >
  fn extract_magnet_size (magnet : & str) -> Option < u64 >
  fn save_pending_magnet (hash : & str , magnet : & str)
  fn load_pending_magnet (hash : & str) -> Option < String >
  fn remove_pending_magnet (hash : & str)
  fn spawn_seedr_download (magnet : & str , api_port : u16) -> Result < () >
  fn handle_seedr_completion (hash : Option < & str > , file_name : & str , total_bytes : u64 , dest_path : Option < & str > , config : & TelegramConfig ,) -> Result < () >
  fn resolve_cloud_id (file_name : & str) -> Option < u64 >
  fn resolve_cloud_id_for (hash : Option < & str > , file_name : & str) -> Option < u64 >
  fn cleanup_seedr_cloud (file_name : & str) -> Result < () , String >
  fn handle_seedr_failure (hash : Option < & str > , error : & str , config : & TelegramConfig ,) -> Result < () >
  ```

### `src/modules/torrent/seedr_eviction.rs` (Role: general, Lines: 355)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_eviction.rs
- **Imports**: use std :: collections :: HashSet , use std :: path :: Path , use super :: scheduler , use super :: seedr , use super :: seedr_tasks :: { self , base_key } 
- **Public Functions & Signatures**:
  ```rust
  fn free_space_for (required : u64) -> Option < u64 >
  ```

### `src/modules/torrent/seedr_health.rs` (Role: general, Lines: 147)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_health.rs
- **Imports**: use anyhow :: Context , use reqwest :: blocking :: Client , use std :: time :: Duration , use super :: api , use super :: queue :: { self , QueueState } , use super :: scheduler , use super :: seedr :: { load_pending_magnet , remove_pending_magnet } , use super :: seedr_tasks , use crate :: notify :: config :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn record_active_health (config : & TelegramConfig)
  ```

### `src/modules/torrent/seedr_reaper.rs` (Role: general, Lines: 136)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_reaper.rs
- **Imports**: use std :: collections :: HashSet , use super :: seedr_tasks :: { base_key , fetch_live_list , load_local_tasks , tasks_dir } 
- **Public Functions & Signatures**:
  ```rust
  fn tracked_names () -> HashSet < String >
  fn tracked_names_from (entries : & [super :: queue :: QueueEntry]) -> HashSet < String >
  fn reap_untracked_cloud () -> Option < Vec < String > >
  fn reap_untracked_cloud_with (tracked : & HashSet < String >) -> Option < Vec < String > >
  fn notify_reaped (names : & [String])
  ```

### `src/modules/torrent/seedr_retry.rs` (Role: general, Lines: 148)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_retry.rs
- **Imports**: use std :: collections :: HashSet , use reqwest :: blocking :: Client , use super :: api :: { self , TorrentInfo } , use super :: queue :: { self , QueueState } , use super :: seedr_tasks :: { self , base_key } , use super :: { scheduler , seedr_eviction } , use crate :: notify :: config :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn retry_candidates (client : & Client , config : & TelegramConfig)
  ```

### `src/modules/torrent/seedr_tasks/index.rs` (Role: general, Lines: 104)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_tasks/index.rs
- **Imports**: use std :: collections :: HashSet , use super :: SeedrCloudList 

### `src/modules/torrent/seedr_tasks/tests.rs` (Role: general, Lines: 101)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_tasks/tests.rs
- **Imports**: use super :: * 

### `src/modules/torrent/seedr_tasks.rs` (Role: general, Lines: 353)
- **Responsibility**: Core general logic in src/modules/torrent/seedr_tasks.rs
- **Imports**: use serde :: Deserialize , use std :: path :: { Path , PathBuf } , pub (crate) use index :: { base_key , normalize , LiveIndex } 
- **Types & Enums**:
  ```rust
  pub struct SeedrTaskState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn seedr_space_snapshot () -> Option < (u64 , u64) >
  fn seedr_available_bytes () -> Option < u64 >
  fn get_active_seedr_tasks () -> Vec < SeedrTaskState >
  fn format_seedr_tasks_section (tasks : & [SeedrTaskState]) -> String
  ```

### `src/modules/torrent/telegram.rs` (Role: general, Lines: 135)
- **Responsibility**: Core general logic in src/modules/torrent/telegram.rs
- **Imports**: use anyhow :: Result , use std :: fs , use std :: io :: { self , Write } , use std :: path :: Path , use std :: process :: Command , pub use crate :: notify :: TelegramConfig , use crate :: runner :: Runner 
- **Public Functions & Signatures**:
  ```rust
  fn prompt_telegram_config (_runner : & mut Runner , non_interactive : bool ,) -> Result < Option < TelegramConfig > >
  fn install_bot_service (home : & str) -> Result < () >
  fn configure_autorun (lines : & mut Vec < String > , enabled : bool)
  ```

### `src/modules/torrent.rs` (Role: general, Lines: 295)
- **Responsibility**: Core general logic in src/modules/torrent.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: { bail , Context , Result } , use colored :: Colorize , use std :: fs , use std :: io :: { self , BufRead , Write } , use std :: path :: Path , pub (crate) use prefs :: { apply_credentials , apply_default_preferences , insert_into_section } 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner , non_interactive : bool) -> Result < () >
  ```

### `src/modules/trash.rs` (Role: general, Lines: 16)
- **Responsibility**: Core general logic in src/modules/trash.rs
- **Imports**: use crate :: runner :: Runner , use anyhow :: Result 
- **Public Functions & Signatures**:
  ```rust
  fn setup (runner : & mut Runner) -> Result < () >
  ```

### `src/modules.rs` (Role: general, Lines: 381)
- **Responsibility**: Core general logic in src/modules.rs
- **Imports**: use crate :: configs , use crate :: runner :: Runner , use anyhow :: Result , use colored :: Colorize , use std :: collections :: HashSet 
- **Types & Enums**:
  ```rust
  pub struct Module
  ```
- **Public Functions & Signatures**:
  ```rust
  fn requires_sudo (modules : & [String]) -> bool
  fn get_available_modules () -> Vec < Module >
  fn resolve_dependencies (selected_ids : & [String]) -> Vec < String >
  fn execute_module (module_id : & str , runner : & mut Runner , non_interactive : bool) -> Result < () >
  fn run_system_check ()
  ```

### `src/notify/client.rs` (Role: cli, Lines: 140)
- **Responsibility**: Core cli logic in src/notify/client.rs
- **Imports**: use anyhow :: { Context , Result } , use reqwest :: blocking :: Client , use std :: fmt :: Write as _ , use std :: time :: Duration 
- **Public Functions & Signatures**:
  ```rust
  fn escape_html (input : & str) -> String
  fn ist_timestamp () -> String
  fn finalize_telegram_message (text : & str) -> String
  fn send_telegram_alert (client : & Client , token : & str , chat_id : & str , text : & str) -> Result < () >
  fn send_alert (token : & str , chat_id : & str , text : & str) -> Result < () >
  fn format_card (category : & str , badge : & str , fields : & [(& str , & str)]) -> String
  ```

### `src/notify/config.rs` (Role: general, Lines: 228)
- **Responsibility**: Core general logic in src/notify/config.rs
- **Imports**: use anyhow :: Result , use serde :: { Deserialize , Serialize } , use std :: fs , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub struct TelegramConfig
  ```
- **Public Functions & Signatures**:
  ```rust
  fn with_chat_id (& self , chat_id : & str) -> Self
  fn primary_config_path () -> PathBuf
  fn legacy_config_path () -> PathBuf
  fn candidate_paths () -> Vec < PathBuf >
  fn load () -> Result < Self >
  fn save (& self) -> Result < () >
  fn save_to (& self , config_dir : & Path) -> Result < () >
  ```

### `src/notify/hooks/linger.rs` (Role: general, Lines: 178)
- **Responsibility**: Core general logic in src/notify/hooks/linger.rs
- **Imports**: use std :: fs , use std :: path :: { Path , PathBuf } , use std :: process :: Command 
- **Public Functions & Signatures**:
  ```rust
  fn resolve_target_home () -> String
  fn remove_superseded_user_unit (name : & str)
  fn ensure_user_linger () -> Option < String >
  ```

### `src/notify/hooks.rs` (Role: general, Lines: 345)
- **Responsibility**: Core general logic in src/notify/hooks.rs
- **Imports**: use std :: fmt :: Write as _ , use std :: fs , use std :: path :: Path , use std :: process :: Command , pub use linger :: ensure_user_linger 
- **Public Functions & Signatures**:
  ```rust
  fn install_hooks (bin_path : & Path)
  ```

### `src/notify/power/lock.rs` (Role: general, Lines: 107)
- **Responsibility**: Core general logic in src/notify/power/lock.rs
- **Imports**: use anyhow :: { anyhow , Context , Result } , use std :: fs , use std :: io :: Write , use std :: path :: { Path , PathBuf } 

### `src/notify/power/sensors.rs` (Role: general, Lines: 172)
- **Responsibility**: Core general logic in src/notify/power/sensors.rs
- **Imports**: use std :: fs , use std :: path :: Path , use std :: thread , use std :: time :: Duration 
- **Public Functions & Signatures**:
  ```rust
  fn is_ac_online () -> bool
  fn read_battery_percent () -> Option < u8 >
  fn read_battery_status () -> Option < String >
  fn read_cpu_temp () -> Option < f64 >
  fn read_cpu_usage () -> Option < f64 >
  fn sample_cpu_usage (previous : & mut Option < (u64 , u64) >) -> Option < f64 >
  ```

### `src/notify/power.rs` (Role: general, Lines: 368)
- **Responsibility**: Core general logic in src/notify/power.rs
- **Imports**: use anyhow :: Result , use std :: fs , use std :: io :: Write , use std :: path :: Path , use std :: thread , use std :: time :: { Duration , SystemTime } , use super :: client :: { format_card , send_alert } , use super :: config :: TelegramConfig , use crate :: settings :: Settings , use lock :: acquire_pid_lock , pub use sensors :: { is_ac_online , read_battery_percent , read_battery_status , read_cpu_temp , read_cpu_usage , sample_cpu_usage , } 
- **Public Functions & Signatures**:
  ```rust
  fn send_power_event (config : & TelegramConfig , status : & str) -> Result < () >
  fn run_battery_watch (config : & TelegramConfig) -> Result < () >
  fn should_power_off (pct : u8 , ac_online : bool , settings : & Settings , already_fired : bool ,) -> bool
  ```

### `src/notify/server.rs` (Role: general, Lines: 388)
- **Responsibility**: Core general logic in src/notify/server.rs
- **Imports**: use anyhow :: { Context , Result } , use serde :: Deserialize , use std :: io :: { BufRead , BufReader , Read , Write } , use std :: net :: { TcpListener , TcpStream } , use std :: sync :: Arc , use std :: time :: Duration , use super :: config :: TelegramConfig , use super :: system :: send_custom_notification 
- **Public Functions & Signatures**:
  ```rust
  fn spawn_background_server (config : TelegramConfig , port : u16)
  fn run_server (config : TelegramConfig , port : u16) -> Result < () >
  ```

### `src/notify/session.rs` (Role: general, Lines: 150)
- **Responsibility**: Core general logic in src/notify/session.rs
- **Imports**: use std :: ffi :: CString , use std :: fs , use std :: io :: Write as _ , use std :: os :: unix :: ffi :: OsStrExt , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub enum LoginOutcome
  ```
- **Public Functions & Signatures**:
  ```rust
  fn ensure_shared_state_dir () -> bool
  fn log_login (user : & str , ip : & str , service : & str , tty : & str , _outcome : LoginOutcome)
  ```

### `src/notify/shutdown.rs` (Role: general, Lines: 68)
- **Responsibility**: Core general logic in src/notify/shutdown.rs
- **Imports**: use std :: process :: Command , use std :: time :: Duration , use anyhow :: Result , use super :: client :: { format_card , send_alert } , use super :: config :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn send_shutdown_notification (config : & TelegramConfig) -> Result < () >
  ```

### `src/notify/style.rs` (Role: general, Lines: 138)
- **Responsibility**: Core general logic in src/notify/style.rs
- **Public Functions & Signatures**:
  ```rust
  fn view (title : & str) -> String
  fn alert (category : & str) -> String
  fn eyebrow (label : & str) -> String
  fn key (label : & str) -> String
  fn row (label : & str , value : & str) -> String
  fn accent (glyph : & str , text : & str) -> String
  fn card (content : & str) -> String
  fn drawer (content : & str) -> String
  fn status_dot (pct : u8) -> & 'static str
  fn service_dot (state : & str) -> & 'static str
  ```

### `src/notify/system.rs` (Role: general, Lines: 365)
- **Responsibility**: Core general logic in src/notify/system.rs
- **Imports**: use anyhow :: Result , use std :: fs , use std :: mem :: MaybeUninit , use std :: process :: Command , use std :: time :: Duration , use super :: client :: { escape_html , format_card , send_alert } , use super :: config :: TelegramConfig 
- **Public Functions & Signatures**:
  ```rust
  fn send_boot_notification (config : & TelegramConfig) -> Result < () >
  fn send_login_notification (config : & TelegramConfig , user : Option < & str > , ip : Option < & str > , service : Option < & str > , tty : Option < & str > ,)
  fn send_custom_notification (config : & TelegramConfig , message : & str , title : Option < & str > , level : & str ,) -> Result < () >
  fn get_hostname (config : & TelegramConfig) -> String
  fn get_public_ip () -> String
  fn get_tailscale_ip () -> String
  fn get_kernel () -> String
  fn get_uptime () -> String
  fn get_memory_stats () -> Option < (u64 , u64) >
  fn get_disk_stats () -> Option < (u64 , u64) >
  fn format_usage (used : u64 , total : u64) -> String
  fn send_audio_strip_notification (config : & TelegramConfig , args : & crate :: notify :: AudioStripArgs ,) -> Result < () >
  ```

### `src/notify.rs` (Role: general, Lines: 196)
- **Responsibility**: Core general logic in src/notify.rs
- **Imports**: use anyhow :: Result , use clap :: Subcommand , use colored :: Colorize , pub use config :: TelegramConfig 
- **Types & Enums**:
  ```rust
  pub enum NotifySubcommand
  pub struct AudioStripArgs
  ```
- **Public Functions & Signatures**:
  ```rust
  fn handle_cli (cmd : NotifySubcommand) -> Result < () >
  ```

### `src/orchestrate.rs` (Role: general, Lines: 95)
- **Responsibility**: Core general logic in src/orchestrate.rs
- **Imports**: use crate :: modules :: { self , execute_module , get_available_modules } , use crate :: runner :: { self , Runner } , use crate :: { state , summary } , use anyhow :: Result , use colored :: Colorize , use std :: io :: IsTerminal 
- **Public Functions & Signatures**:
  ```rust
  fn run_selected (selected : & [String] , runner : & mut Runner , yes : bool) -> Result < () >
  fn run_all_modules (runner : & mut Runner , all : bool , yes : bool) -> Result < () >
  ```

### `src/runner.rs` (Role: general, Lines: 262)
- **Responsibility**: Core general logic in src/runner.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use indicatif :: { ProgressBar , ProgressStyle } , use std :: fs :: { self , File , OpenOptions } , use std :: io :: { Read , Write } , use std :: path :: { Path , PathBuf } , use std :: process :: { Command , Stdio } , use std :: time :: Duration 
- **Types & Enums**:
  ```rust
  pub struct Runner
  ```
- **Public Functions & Signatures**:
  ```rust
  fn format_duration (d : Duration) -> String
  fn new (dry_run : bool , verbose : bool) -> Result < Self >
  fn command_exists (cmd : & str) -> bool
  fn ensure_sudo (& self) -> Result < () >
  fn create_spinner (message : & str) -> ProgressBar
  fn exec_silent (& mut self , desc : & str , program : & str , args : & [& str]) -> Result < () >
  fn exec_bash (& mut self , desc : & str , script : & str) -> Result < () >
  fn apt_install (& mut self , desc : & str , packages : & [& str]) -> Result < () >
  fn apt_update (& mut self) -> Result < () >
  ```

### `src/settings/model.rs` (Role: general, Lines: 386)
- **Responsibility**: Core general logic in src/settings/model.rs
- **Imports**: use anyhow :: { bail , Result } , use serde :: { Deserialize , Serialize } 
- **Types & Enums**:
  ```rust
  pub struct BatterySettings
  pub struct PowerSettings
  pub struct UiSettings
  pub struct StorageSettings
  pub struct AutoPoweronSettings
  pub struct Settings
  ```
- **Public Functions & Signatures**:
  ```rust
  fn validate (& self) -> Result < () >
  fn parse_thresholds (raw : & str) -> Result < Vec < u8 > >
  fn validate_prune (threshold : u8 , target : u8) -> Result < () >
  ```

### `src/settings/store.rs` (Role: general, Lines: 171)
- **Responsibility**: Core general logic in src/settings/store.rs
- **Imports**: use anyhow :: { Context , Result } , use std :: fs , use std :: path :: { Path , PathBuf } , use super :: model :: Settings 
- **Public Functions & Signatures**:
  ```rust
  fn config_dir () -> PathBuf
  fn path () -> PathBuf
  fn candidate_paths () -> Vec < PathBuf >
  fn load () -> Result < Settings >
  fn load_or_default () -> Settings
  fn save (settings : & Settings) -> Result < PathBuf >
  ```

### `src/settings.rs` (Role: general, Lines: 21)
- **Responsibility**: Core general logic in src/settings.rs
- **Imports**: pub use model :: { validate_prune , AutoPoweronSettings , Settings , DEFAULT_ALERTS , MAX_AUTO_POWERON_DELAY , MAX_CHARGE , MAX_POWEROFF , MAX_PRUNE , MIN_AUTO_POWERON_DELAY , MIN_CHARGE , MIN_POWEROFF , MIN_PRUNE , MIN_PRUNE_GAP , MIN_PRUNE_TARGET , } , pub use store :: { config_dir , load , load_or_default , path as settings_path , save } 
- **Public Functions & Signatures**:
  ```rust
  fn effective_charge_limit () -> u8
  ```

### `src/state.rs` (Role: general, Lines: 133)
- **Responsibility**: Core general logic in src/state.rs
- **Imports**: use anyhow :: { Context , Result } , use colored :: Colorize , use serde :: { Deserialize , Serialize } , use std :: fs , use std :: io :: { self , BufRead , Write } , use std :: path :: { Path , PathBuf } 
- **Types & Enums**:
  ```rust
  pub struct RunState
  ```
- **Public Functions & Signatures**:
  ```rust
  fn load () -> Option < Self >
  fn save (& self) -> Result < () >
  fn clear ()
  fn mark_done (& mut self , module_id : & str) -> Result < () >
  fn resolve_resume (module_ids : Vec < String > , non_interactive : bool ,) -> Result < (Vec < String > , RunState) >
  ```

### `src/summary.rs` (Role: general, Lines: 100)
- **Responsibility**: Core general logic in src/summary.rs
- **Imports**: use crate :: runner , use colored :: Colorize 
- **Public Functions & Signatures**:
  ```rust
  fn print_summary (module_ids : & [String] , total_duration : std :: time :: Duration , timings : & [(String , std :: time :: Duration)] ,)
  ```

### `src/tui/actions/helpers.rs` (Role: tui, Lines: 70)
- **Responsibility**: Core tui logic in src/tui/actions/helpers.rs
- **Imports**: use crate :: tui :: RunOptions , use anyhow :: { bail , Context , Result } , use std :: process :: Command , use std :: time :: Duration 

### `src/tui/actions/service_ops.rs` (Role: tui, Lines: 59)
- **Responsibility**: Core tui logic in src/tui/actions/service_ops.rs
- **Imports**: use std :: process :: Command , use anyhow :: { bail , Context } , use crate :: tui :: RunOptions , use super :: { suspend , Effect } 
- **Public Functions & Signatures**:
  ```rust
  fn service_action (name : String , is_user : bool , restart : bool , opts : RunOptions) -> Effect
  fn container_action (name : String , restart : bool) -> Effect
  ```

### `src/tui/actions/tests.rs` (Role: tui, Lines: 6)
- **Responsibility**: Core tui logic in src/tui/actions/tests.rs
- **Imports**: use super :: INSTALL_HOOKS_ARGS 

### `src/tui/actions.rs` (Role: tui, Lines: 373)
- **Responsibility**: Core tui logic in src/tui/actions.rs
- **Imports**: use std :: process :: Command , use anyhow :: { bail , Context , Result } , use crate :: tui :: app :: { Action , App , ToastLevel } , use crate :: tui :: RunOptions , use helpers :: { ensure_sudo , run_root , with_timeout } , use service_ops :: { container_action , service_action } 
- **Types & Enums**:
  ```rust
  pub struct Suspended
  pub enum Effect
  ```
- **Public Functions & Signatures**:
  ```rust
  fn execute (app : & mut App , action : Action , opts : RunOptions) -> Effect
  ```

### `src/tui/app/forms.rs` (Role: tui, Lines: 157)
- **Responsibility**: Core tui logic in src/tui/app/forms.rs
- **Imports**: use crate :: notify :: config :: TelegramConfig , use crate :: settings :: Settings , use crate :: tui :: system , use super :: { App , InputTarget , ProvisionRow , TextInput , ToastLevel } 
- **Public Functions & Signatures**:
  ```rust
  fn open_input (& mut self , target : InputTarget)
  fn submit_input (& mut self)
  fn mask_secret (value : & str) -> String
  ```

### `src/tui/app/refresh.rs` (Role: tui, Lines: 90)
- **Responsibility**: Core tui logic in src/tui/app/refresh.rs
- **Imports**: use std :: time :: { Duration , Instant } , use crate :: tui :: refresh :: { Payload , Poll } , use super :: { App , RefreshState , ToastLevel } 
- **Public Functions & Signatures**:
  ```rust
  fn request_refresh (& mut self) -> bool
  fn poll_refresh (& mut self)
  fn maybe_request_refresh (& mut self)
  fn is_refreshing (& self) -> bool
  ```

### `src/tui/app.rs` (Role: tui, Lines: 364)
- **Responsibility**: Core tui logic in src/tui/app.rs
- **Imports**: use std :: time :: { Duration , Instant } , use crate :: notify :: config :: TelegramConfig , use crate :: settings :: Settings , use crate :: tui :: refresh :: Worker , use crate :: tui :: system :: { self , ServiceRow , Snapshot } , pub use forms :: mask_secret , use forms :: { provision_rows , settings_warning , telegram_state } 
- **Types & Enums**:
  ```rust
  pub enum Tab
  pub enum Focus
  pub enum InputTarget
  pub enum Action
  pub enum ToastLevel
  pub struct Toast
  pub struct Confirm
  pub struct ChoiceOption
  pub struct Choice
  pub struct TextInput
  pub struct ProvisionRow
  pub struct App
  ```
- **Public Functions & Signatures**:
  ```rust
  const fn title (self) -> & 'static str
  const fn subtitle (self) -> & 'static str
  const fn index (self) -> usize
  const fn next (self) -> Self
  const fn prev (self) -> Self
  fn alive (& self) -> bool
  fn new () -> Self
  fn new_plain () -> Self
  fn cursor (& self) -> usize
  fn set_cursor (& mut self , cursor : usize)
  fn set_tab (& mut self , tab : Tab)
  fn next_tab (& mut self)
  fn prev_tab (& mut self)
  fn toast (& mut self , message : impl Into < String > , level : ToastLevel)
  fn save_settings (& mut self)
  fn reload_settings (& mut self)
  fn telegram_ready (& self) -> bool
  fn telegram_status (& self) -> & 'static str
  ```

### `src/tui/input.rs` (Role: tui, Lines: 233)
- **Responsibility**: Core tui logic in src/tui/input.rs
- **Imports**: use crossterm :: event :: { KeyCode , KeyEvent , KeyModifiers } , use crate :: tui :: actions :: Effect , use crate :: tui :: app :: { Action , App , Focus , Tab } , use crate :: tui :: views 
- **Public Functions & Signatures**:
  ```rust
  fn handle_key (app : & mut App , key : KeyEvent) -> Effect
  ```

### `src/tui/refresh.rs` (Role: tui, Lines: 82)
- **Responsibility**: Core tui logic in src/tui/refresh.rs
- **Imports**: use std :: sync :: mpsc :: { self , Receiver , Sender , TryRecvError } , use std :: thread :: { self , JoinHandle } , use crate :: tui :: system :: { self , CpuSampler , ServiceRow , Snapshot } 
- **Types & Enums**:
  ```rust
  pub struct Payload
  pub enum Poll
  pub struct Worker
  ```
- **Public Functions & Signatures**:
  ```rust
  fn spawn (module_ids : Vec < String >) -> Self
  fn request (& self) -> bool
  fn poll (& self) -> Poll
  ```

### `src/tui/render.rs` (Role: tui, Lines: 363)
- **Responsibility**: Core tui logic in src/tui/render.rs
- **Imports**: use ratatui :: { layout :: { Constraint , Layout , Rect } , style :: { Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Paragraph , Wrap } , Frame , } , use crate :: tui :: app :: { App , Choice , Confirm , Focus , Tab , TextInput , ToastLevel } , use crate :: tui :: views , use crate :: tui :: widgets :: { centered_box , centered_rect , modal_frame , tail , theme , truncate } 
- **Public Functions & Signatures**:
  ```rust
  fn draw (f : & mut Frame , app : & App)
  ```

### `src/tui/run.rs` (Role: tui, Lines: 199)
- **Responsibility**: Core tui logic in src/tui/run.rs
- **Imports**: use std :: io :: { self , IsTerminal } , use std :: time :: Duration , use anyhow :: Result , use crossterm :: { cursor :: { Hide , Show } , event :: { self , Event , KeyEventKind } , execute , style :: ResetColor , terminal :: { disable_raw_mode , enable_raw_mode , EnterAlternateScreen , LeaveAlternateScreen } , } , use ratatui :: { backend :: CrosstermBackend , Terminal } , use crate :: tui :: actions :: { self , Effect , Suspended } , use crate :: tui :: app :: { App , ToastLevel } , use crate :: tui :: { input , render , views , RunOptions } 
- **Public Functions & Signatures**:
  ```rust
  fn run (opts : RunOptions) -> Result < () >
  fn print_plain ()
  ```

### `src/tui/system.rs` (Role: tui, Lines: 265)
- **Responsibility**: Core tui logic in src/tui/system.rs
- **Imports**: use std :: fs , use std :: path :: Path , use std :: process :: Command , use std :: sync :: OnceLock , use crate :: notify :: power :: { is_ac_online , read_battery_percent , read_battery_status , read_cpu_temp , read_cpu_usage , sample_cpu_usage , } , use crate :: notify :: system :: { format_usage , get_disk_stats , get_kernel , get_memory_stats , get_uptime , } 
- **Types & Enums**:
  ```rust
  pub struct Snapshot
  pub struct ServiceRow
  pub struct CpuSampler
  ```
- **Public Functions & Signatures**:
  ```rust
  fn power_label (& self) -> & 'static str
  fn collect_services () -> Vec < ServiceRow >
  fn new () -> Self
  fn sample (& mut self) -> Option < f64 >
  fn collect_fast () -> Snapshot
  fn collect () -> Snapshot
  fn collect_for_worker (sampler : & mut CpuSampler) -> Snapshot
  fn module_installed (id : & str) -> bool
  ```

### `src/tui/views/battery.rs` (Role: tui, Lines: 117)
- **Responsibility**: Core tui logic in src/tui/views/battery.rs
- **Imports**: use crate :: settings :: { MAX_CHARGE , MAX_POWEROFF , MIN_CHARGE , MIN_POWEROFF } , use crate :: tui :: app :: { Action , App , Confirm , InputTarget } , use crate :: tui :: widgets :: { bar , step , Row } 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  fn adjust (app : & mut App , index : usize , delta : i32)
  ```

### `src/tui/views/dashboard.rs` (Role: tui, Lines: 55)
- **Responsibility**: Core tui logic in src/tui/views/dashboard.rs
- **Imports**: use crate :: tui :: app :: { Action , App } , use crate :: tui :: widgets :: { bar , Row } 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  ```

### `src/tui/views/media.rs` (Role: tui, Lines: 120)
- **Responsibility**: Core tui logic in src/tui/views/media.rs
- **Imports**: use std :: path :: Path , use crate :: modules :: media :: disk :: { format_bytes , get_disk_usage } , use crate :: modules :: media :: organizer :: pathing :: get_jellyfin_media_dir , use crate :: settings :: { MAX_PRUNE , MIN_PRUNE , MIN_PRUNE_GAP , MIN_PRUNE_TARGET } , use crate :: tui :: app :: { Action , App , Confirm } , use crate :: tui :: widgets :: { step , Row } 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  fn adjust (app : & mut App , index : usize , delta : i32)
  ```

### `src/tui/views/notifications.rs` (Role: tui, Lines: 60)
- **Responsibility**: Core tui logic in src/tui/views/notifications.rs
- **Imports**: use crate :: notify :: config :: TelegramConfig , use crate :: tui :: app :: { mask_secret , Action , App , Confirm , InputTarget } , use crate :: tui :: widgets :: Row 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  ```

### `src/tui/views/provision.rs` (Role: tui, Lines: 79)
- **Responsibility**: Core tui logic in src/tui/views/provision.rs
- **Imports**: use crate :: tui :: app :: { Action , App , Confirm } , use crate :: tui :: widgets :: Row 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn note (app : & App) -> String
  fn activate (app : & mut App , index : usize) -> Action
  ```

### `src/tui/views/services.rs` (Role: tui, Lines: 96)
- **Responsibility**: Core tui logic in src/tui/views/services.rs
- **Imports**: use crate :: tui :: app :: { Action , App , Choice , ChoiceOption } , use crate :: tui :: widgets :: Row 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  ```

### `src/tui/views/settings.rs` (Role: tui, Lines: 59)
- **Responsibility**: Core tui logic in src/tui/views/settings.rs
- **Imports**: use std :: path :: Path , use crate :: tui :: app :: { Action , App , Confirm , InputTarget } , use crate :: tui :: widgets :: { step , Row } 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  fn adjust (app : & mut App , index : usize , delta : i32)
  ```

### `src/tui/views/updates.rs` (Role: tui, Lines: 39)
- **Responsibility**: Core tui logic in src/tui/views/updates.rs
- **Imports**: use crate :: tui :: app :: { Action , App , Confirm } , use crate :: tui :: widgets :: Row 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn activate (app : & mut App , index : usize) -> Action
  ```

### `src/tui/views.rs` (Role: tui, Lines: 118)
- **Responsibility**: Core tui logic in src/tui/views.rs
- **Imports**: use ratatui :: { layout :: Rect , Frame } , use crate :: tui :: app :: { Action , App , Focus , Tab } , use crate :: tui :: widgets :: { self , Row } 
- **Public Functions & Signatures**:
  ```rust
  fn rows (app : & App) -> Vec < Row >
  fn render (f : & mut Frame , area : Rect , app : & App)
  fn activate (app : & mut App , index : usize) -> Action
  fn adjust (app : & mut App , index : usize , delta : i32)
  fn first_selectable (app : & App) -> usize
  fn move_cursor (app : & mut App , forward : bool)
  fn ensure_cursor (app : & mut App)
  ```

### `src/tui/widgets/theme.rs` (Role: tui, Lines: 94)
- **Responsibility**: Core tui logic in src/tui/widgets/theme.rs
- **Imports**: use std :: sync :: OnceLock , use ratatui :: style :: { Color , Style } 
- **Types & Enums**:
  ```rust
  pub struct Theme
  ```
- **Public Functions & Signatures**:
  ```rust
  fn border (self) -> Style
  fn theme () -> Theme
  ```

### `src/tui/widgets/util.rs` (Role: tui, Lines: 75)
- **Responsibility**: Core tui logic in src/tui/widgets/util.rs
- **Imports**: use ratatui :: layout :: { Constraint , Layout , Rect } 
- **Public Functions & Signatures**:
  ```rust
  fn bar (pct : u8 , width : usize) -> String
  fn centered_rect (percent_x : u16 , percent_y : u16 , area : Rect) -> Rect
  fn centered_box (width_pct : u16 , height : u16 , area : Rect) -> Rect
  fn truncate (text : & str , max : usize) -> String
  fn tail (text : & str , max : usize) -> String
  fn step (value : u8 , delta : i32 , stride : u8 , min : u8 , max : u8) -> u8
  ```

### `src/tui/widgets.rs` (Role: tui, Lines: 313)
- **Responsibility**: Core tui logic in src/tui/widgets.rs
- **Imports**: use ratatui :: { layout :: { Alignment , Rect } , style :: { Color , Modifier , Style } , text :: { Line , Span } , widgets :: { Block , BorderType , Borders , Paragraph } , Frame , } , pub use theme :: { theme , Theme } , pub use util :: { bar , centered_box , centered_rect , step , tail , truncate } 
- **Types & Enums**:
  ```rust
  pub enum RowKind
  pub struct Row
  pub struct Pane
  ```
- **Public Functions & Signatures**:
  ```rust
  fn info (label : impl Into < String > , value : impl Into < String >) -> Self
  fn divider () -> Self
  fn action (label : impl Into < String >) -> Self
  fn action_state (label : impl Into < String > , value : impl Into < String >) -> Self
  fn stepper (label : impl Into < String > , value : u8 , suffix : & 'static str) -> Self
  fn toggle (label : impl Into < String > , on : bool) -> Self
  fn is_selectable (& self) -> bool
  fn render_rows (f : & mut Frame , area : Rect , rows : & [Row] , cursor : usize , pane : Pane < '_ >)
  fn modal_frame (f : & mut Frame , area : Rect , title : & str , accent : Color) -> Rect
  ```

### `src/tui.rs` (Role: tui, Lines: 20)
- **Responsibility**: Core tui logic in src/tui.rs
- **Imports**: pub use app :: Tab , pub use run :: { print_plain , run } 
- **Types & Enums**:
  ```rust
  pub struct RunOptions
  ```

### `src/updater.rs` (Role: general, Lines: 294)
- **Responsibility**: Core general logic in src/updater.rs
- **Imports**: use anyhow :: { bail , Context , Result } , use colored :: Colorize , use reqwest :: blocking :: Client , use serde :: Deserialize , use std :: fs , use std :: os :: unix :: fs :: PermissionsExt , use std :: path :: { Path , PathBuf } , use std :: process :: Command , use std :: time :: { SystemTime , UNIX_EPOCH } 
- **Public Functions & Signatures**:
  ```rust
  fn run_self_update (current_version : & str) -> Result < () >
  fn latest_version () -> Result < String >
  ```

## 4. Execution Lifecycle Trace
1. **Startup**: Entrypoint parses CLI flags & dispatches command.
2. **Execution**: Core domain logic processes inputs and evaluates rules.
3. **Persistence / I/O**: Domain logic calls infra for disk/terminal I/O.
4. **Exit**: Graceful termination with standard exit codes.

## 5. Build, Test & Lint Gates (Not Runtime Verification)
```bash
cargo build --release --target x86_64-unknown-linux-gnu
cargo test --all-targets
cargo clippy --all-targets -- -D warnings && cargo fmt --check
# Gates only; verify changed behavior by running the app/binary/UI.
```
