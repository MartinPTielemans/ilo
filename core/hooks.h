#ifndef BROWSER_CORE_HOOKS_H_
#define BROWSER_CORE_HOOKS_H_

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "base/files/file_path.h"
#include "base/functional/callback_forward.h"
#include "chrome/browser/download/download_confirmation_reason.h"
#include "chrome/browser/download/download_target_determiner_delegate.h"
#include "components/content_settings/core/common/content_settings_types.h"
#include "components/permissions/permission_prompt.h"
#include "components/sync/base/data_type.h"
#include "components/sync/base/passphrase_enums.h"
#include "components/sync/engine/commit_and_get_updates_types.h"
#include "content/common/content_export.h"
#include "content/public/browser/bluetooth_delegate.h"
#include "content/public/browser/global_routing_id.h"
#include "content/public/browser/login_delegate.h"
#include "content/public/browser/weak_document_ptr.h"
#include "extensions/browser/extension_install_prompt_client.h"
#include "url/gurl.h"
#include "url/origin.h"

extern bool g_browser_core_supplies_windows;

namespace base {
class CommandLine;
}

class BrowserWindowInterface;
class GoogleServiceAuthError;
class ExtensionInstallPromptShowParams;
class VideoOverlayWindowViews;
class RenderViewContextMenuBase;
class GURL;
class LoginHandler;
class PrefRegistrySimple;
class Profile;
struct NavigateParams;

namespace content {
class NavigationHandle;
class RenderFrameHost;
class RenderWidgetHost;
class WebContents;
struct MediaStreamRequest;
}

namespace autofill {
class FormData;
}

namespace extensions {
class InstallPromptData;
}

namespace media_router {
class MediaRouterDialogController;
}

namespace mojo {
template <typename ContextType>
class BinderMapWithContext;
}

namespace net {
class AuthChallengeInfo;
}

namespace permissions {
class ChooserController;
class PermissionRequest;
}

namespace policy {
class ConfigurationPolicyProvider;
}

namespace signin {
struct AccessTokenInfo;
class IdentityManager;
}

namespace syncer {
class DataTypeController;
struct SyncAccountInfo;
class SyncInvalidationsService;
class SyncService;
}

namespace sync_pb {
class SyncEntity;
}

namespace gfx {
class Rect;
}

namespace ui {
class Event;
class SimpleMenuModel;
}

extern void (*g_browser_core_adjust_navigate)(NavigateParams& params);

extern media_router::MediaRouterDialogController* (*g_browser_core_cast_dialog)(
    content::WebContents* contents);

extern bool (*g_browser_core_no_http_warning)(content::NavigationHandle* navigation);

extern std::u16string (*g_browser_core_product_name)();

extern bool (*g_browser_core_can_dock_devtools)(BrowserWindowInterface* browser);
extern void (*g_browser_core_update_devtools)(BrowserWindowInterface* browser,
                                              content::WebContents* inspected);
extern void (*g_browser_core_show_devtools)(BrowserWindowInterface* browser,
                                            content::WebContents* inspected);

extern void (*g_browser_core_trim_page_menu)(BrowserWindowInterface* browser,
                                             ui::SimpleMenuModel& menu);

extern std::unique_ptr<RenderViewContextMenuBase> (*g_browser_core_show_page_menu)(
    content::WebContents* contents,
    std::unique_ptr<RenderViewContextMenuBase> menu);

extern std::unique_ptr<permissions::PermissionPrompt> (*g_browser_core_permission_prompt)(
    content::WebContents* contents,
    permissions::PermissionPrompt::Delegate* delegate);

extern base::OnceClosure (*g_browser_core_device_chooser)(
    content::RenderFrameHost* owner,
    std::unique_ptr<permissions::ChooserController> controller);

extern void (*g_browser_core_bluetooth_pair)(
    content::RenderFrameHost* frame,
    const std::u16string& device_identifier,
    content::BluetoothDelegate::PairPromptCallback callback,
    content::BluetoothDelegate::PairingKind pairing_kind,
    const std::optional<std::u16string>& pin);

extern void (*g_browser_core_extension_install_dialog)(
    std::unique_ptr<ExtensionInstallPromptShowParams> show_params,
    extensions::ExtensionInstallPromptClient::DoneCallback done_callback,
    std::unique_ptr<extensions::InstallPromptData> prompt);

extern void (*g_browser_core_populate_frame_binders)(
    mojo::BinderMapWithContext<content::RenderFrameHost*>* map);

extern void (*g_browser_core_password_prompt)(content::WebContents* contents, bool show);
extern void (*g_browser_core_open_links)(const std::vector<GURL>& urls);
extern void (*g_browser_core_open_command_line)(const base::CommandLine& command_line,
                                                const base::FilePath& cur_dir,
                                                Profile* profile,
                                                bool process_startup);
extern void (*g_browser_core_update_target_url)(BrowserWindowInterface* browser,
                                                content::WebContents* source,
                                                const GURL& url);

extern void (*g_browser_core_page_hung)(content::WebContents* contents,
                                        content::RenderWidgetHost* widget,
                                        base::RepeatingClosure restart_hang_monitor);

extern void (*g_browser_core_offline_game)(content::WebContents* contents, bool running);

extern bool (*g_browser_core_split_together)(content::WebContents* contents,
                                             content::WebContents* other);

extern base::FilePath (*g_browser_core_find_native_host)(const std::string& name);

extern void (*g_browser_core_wayland_dispatched)();

extern std::unique_ptr<LoginHandler> (*g_browser_core_login_handler)(
    const net::AuthChallengeInfo& auth_info,
    content::WebContents* web_contents,
    content::LoginDelegate::LoginAuthRequiredCallback auth_required_callback);

extern void (*g_browser_core_external_protocol_dialog)(
    const GURL& url,
    content::WebContents* web_contents,
    const std::optional<url::Origin>& initiating_origin,
    content::WeakDocumentPtr initiator_document,
    const std::u16string& program_name);
extern void (*g_browser_core_load_bundled_extensions)(Profile* profile);

extern policy::ConfigurationPolicyProvider* (*g_browser_core_policy_provider)();

extern syncer::SyncAccountInfo (*g_browser_core_sync_account)(
    const signin::IdentityManager* identity_manager);
extern void (*g_browser_core_sync_token)(
    const signin::IdentityManager* identity_manager,
    base::OnceCallback<void(GoogleServiceAuthError, signin::AccessTokenInfo)> done);
extern void (*g_browser_core_sync_account_watch)(const signin::IdentityManager* identity_manager,
                                                 base::RepeatingClosure changed);

extern std::unique_ptr<syncer::SyncInvalidationsService> (*g_browser_core_sync_invalidations)(
    Profile* profile);

extern GURL (*g_browser_core_sync_url)();

extern bool (*g_browser_core_sync_hold_commit)(syncer::DataType type,
                                               bool encrypted,
                                               syncer::PassphraseType passphrase);
extern void (*g_browser_core_sync_commit)(syncer::DataType type,
                                          syncer::CommitRequestDataList& commit);
extern bool (*g_browser_core_sync_keep_update)(syncer::DataType type,
                                               bool encrypted,
                                               const sync_pb::SyncEntity& update);

extern bool (*g_browser_core_sync_tab)(content::WebContents* contents);

extern std::string (*g_browser_core_sync_password_tag)(const std::string& tag);

extern std::vector<std::unique_ptr<syncer::DataTypeController>> (*g_browser_core_sync_controllers)(
    Profile* profile,
    syncer::SyncService* sync_service);
extern bool (*g_browser_core_component_allowed)(const std::string& id);

extern bool (*g_browser_core_no_passwords)(content::WebContents* contents);

extern bool (*g_browser_core_no_autofill)(content::WebContents* contents);

extern void (*g_browser_core_password_forms_rendered)(content::RenderFrameHost* frame,
                                                      const std::vector<autofill::FormData>& forms);

extern bool (*g_browser_core_refuse_passkey)(content::WebContents* contents, bool asks);

extern bool (*g_browser_core_passkey_normal_wording)(content::WebContents* contents);

extern std::string (*g_browser_core_touch_id_keychain_group)();

extern bool (*g_browser_core_mini_player_event)(VideoOverlayWindowViews* window, ui::Event* event);
extern gfx::Rect (*g_browser_core_mini_player_place)(VideoOverlayWindowViews* window,
                                                     const gfx::Rect& bounds,
                                                     bool shown,
                                                     const gfx::Rect& work_area);
extern void (*g_browser_core_mini_player_left)(VideoOverlayWindowViews* window);
extern void (*g_browser_core_mini_player_laid_out)(VideoOverlayWindowViews* window);

extern void (*g_browser_core_register_local_state)(PrefRegistrySimple* registry);

extern bool (*g_browser_core_activate_contents)(content::WebContents* contents);

extern bool (*g_browser_core_page_file_dialog)(content::WebContents* contents, int kind);

extern void (*g_browser_core_page_files_chosen)(content::WebContents* contents, bool any);

extern bool (*g_browser_core_no_permission)(content::RenderFrameHost* frame,
                                            ContentSettingsType type);
extern void (*g_browser_core_permission_refused)(content::RenderFrameHost* frame,
                                                 ContentSettingsType type);

extern bool (*g_browser_core_takes_permission_request)(content::RenderFrameHost* frame,
                                                       permissions::PermissionRequest* request);

extern bool (*g_browser_core_no_media_access)(content::WebContents* contents,
                                              const content::MediaStreamRequest& request);

CONTENT_EXPORT extern bool (*g_browser_core_no_clipboard_write)(content::RenderFrameHost* frame);

CONTENT_EXPORT extern bool (*g_browser_core_no_file_handle)(content::GlobalRenderFrameHostId frame,
                                                            bool site_storage);

extern bool (*g_browser_core_no_print)(content::RenderFrameHost* frame, bool by_users_command);

extern bool (*g_browser_core_no_share)(content::RenderFrameHost* frame);

extern bool (*g_browser_core_no_app_install)(content::WebContents* contents);

CONTENT_EXPORT extern bool (*g_browser_core_no_page_popup)(content::RenderFrameHost* frame,
                                                           bool system_menu);

extern bool (*g_browser_core_takes_download_question)(
    download::DownloadItem* download,
    const base::FilePath& suggested_path,
    DownloadConfirmationReason reason,
    DownloadTargetDeterminerDelegate::ConfirmationCallback* callback);

#endif
