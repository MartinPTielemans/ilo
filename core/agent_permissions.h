#ifndef BROWSER_CORE_AGENT_PERMISSIONS_H_
#define BROWSER_CORE_AGENT_PERMISSIONS_H_

#include "base/files/file_path.h"
#include "browser_core/agent_permission_rule.h"
#include "chrome/browser/download/download_confirmation_reason.h"
#include "chrome/browser/download/download_target_determiner_delegate.h"
#include "components/content_settings/core/common/content_settings_types.h"
#include "content/public/browser/global_routing_id.h"

namespace content {
class RenderFrameHost;
class WebContents;
struct MediaStreamRequest;
}

namespace permissions {
class PermissionRequest;
}

namespace browser_core {

bool NoPermission(content::RenderFrameHost* frame, ContentSettingsType type);

void PermissionRefused(content::RenderFrameHost* frame, ContentSettingsType type);

bool TakesPermissionRequest(content::RenderFrameHost* frame,
                            permissions::PermissionRequest* request);

bool NoMediaAccess(content::WebContents* contents, const content::MediaStreamRequest& request);

bool NoClipboardWrite(content::RenderFrameHost* frame);

bool NoFileHandle(content::GlobalRenderFrameHostId frame, bool site_storage);

bool NoColorPicker(content::RenderFrameHost* frame);

bool NoPrint(content::RenderFrameHost* frame, bool by_users_command);

void ClosePrintPreview(content::WebContents* contents);

bool NoClientCertificate(content::WebContents* contents, bool any_to_offer);

bool NoPagePopup(content::RenderFrameHost* frame, bool system_menu);

bool TakesDownloadQuestion(download::DownloadItem* download,
                           const base::FilePath& suggested_path,
                           DownloadConfirmationReason reason,
                           DownloadTargetDeterminerDelegate::ConfirmationCallback* callback);

bool NoCast(content::WebContents* contents);

bool NoShare(content::RenderFrameHost* frame);

bool NoAppInstall(content::WebContents* contents);

bool NoDigitalIdentity(content::WebContents* contents);

bool NoFederatedSignIn(content::WebContents* contents);

bool NoExtensionInstall(content::WebContents* contents);

void CloseTabDialogs(content::WebContents* contents);

void NoteRefused(agent_permission_rule::Kind kind,
                 content::RenderFrameHost* frame,
                 bool cancelled_question = false);
void NoteRefused(agent_permission_rule::Kind kind, content::WebContents* contents);

}

#endif
