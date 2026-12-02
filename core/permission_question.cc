#include "browser_core/permission_question.h"

#include <algorithm>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "base/functional/bind.h"
#include "base/memory/ptr_util.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "browser_core/host.h"
#include "browser_core/tab.h"
#include "chrome/browser/permissions/system/system_permission_settings.h"
#include "components/content_settings/core/common/content_settings_types.h"
#include "components/permissions/embedded_permission_prompt_flow_model.h"
#include "components/permissions/permission_request.h"
#include "components/permissions/permission_request_enums.h"
#include "components/permissions/permission_request_manager.h"
#include "components/permissions/permission_uma_constants.h"
#include "components/url_formatter/elide_url.h"

namespace browser_core {

namespace {

std::map<bc_id, raw_ptr<PermissionQuestion>>& Questions() {
  static base::NoDestructor<std::map<bc_id, raw_ptr<PermissionQuestion>>> questions;
  return *questions;
}

using Screen = permissions::EmbeddedPermissionPromptFlowModel::Variant;

class SystemAsk : public permissions::PermissionPrompt {
 public:
  explicit SystemAsk(permissions::PermissionPrompt::Delegate* delegate)
      : delegate_(delegate->GetWeakPtr()) {
    for (const std::unique_ptr<permissions::PermissionRequest>& request : delegate->Requests()) {
      types_.push_back(request->GetContentSettingsType());
    }
    for (ContentSettingsType type : types_) {
      system_permission_settings::Request(
          type, base::BindOnce(&SystemAsk::Answered, weak_factory_.GetWeakPtr()));
    }
  }

  bool UpdateAnchor() override { return true; }
  TabSwitchingBehavior GetTabSwitchingBehavior() override { return kKeepPromptAlive; }
  permissions::PermissionPromptDisposition GetPromptDisposition() const override {
    return permissions::PermissionPromptDisposition::ELEMENT_ANCHORED_BUBBLE;
  }
  bool IsAskPrompt() const override { return false; }
  std::optional<gfx::Rect> GetViewBoundsInScreen() const override { return std::nullopt; }
  std::vector<permissions::ElementAnchoredBubbleVariant> GetPromptVariants() const override {
    return {};
  }
  std::optional<permissions::feature_params::PermissionElementPromptPosition> GetPromptPosition()
      const override {
    return std::nullopt;
  }

 private:
  void Answered() {
    if (!delegate_ || std::ranges::any_of(types_, &system_permission_settings::CanPrompt)) {
      return;
    }
    delegate_->AdvanceOrFinalizeEmbeddedPromptFlow();
  }

  const base::WeakPtr<permissions::PermissionPrompt::Delegate> delegate_;
  std::vector<ContentSettingsType> types_;
  base::WeakPtrFactory<SystemAsk> weak_factory_{this};
};

void OpenDeniedSettings(content::WebContents* contents,
                        permissions::PermissionPrompt::Delegate* delegate) {
  for (const std::unique_ptr<permissions::PermissionRequest>& request : delegate->Requests()) {
    if (system_permission_settings::IsDenied(request->GetContentSettingsType())) {
      system_permission_settings::OpenSystemSettings(contents, request->GetContentSettingsType());
      return;
    }
  }
}

}

std::unique_ptr<permissions::PermissionPrompt> PermissionQuestion::Create(
    content::WebContents* contents,
    permissions::PermissionPrompt::Delegate* delegate) {
  if (delegate->ShouldCurrentRequestUseQuietUI()) {
    return nullptr;
  }
  const permissions::EmbeddedPermissionPromptFlowModel* flow =
      delegate->GetEmbeddedPromptFlowModel();
  switch (flow ? flow->prompt_variant() : Screen::kAsk) {
    case Screen::kAsk:
    case Screen::kPreviouslyDenied:
      return base::WrapUnique(new PermissionQuestion(Tab::IdOf(contents), delegate));
    case Screen::kOsPrompt:
      return std::make_unique<SystemAsk>(delegate);
    case Screen::kOsSystemSettings:
      if (!delegate->WasCurrentRequestAlreadyDisplayed()) {
        OpenDeniedSettings(contents, delegate);
      }
      return nullptr;
    case Screen::kUninitialized:
    case Screen::kAdministratorGranted:
    case Screen::kPreviouslyGranted:
    case Screen::kAdministratorDenied:
      return nullptr;
  }
}

PermissionQuestion::PermissionQuestion(bc_id tab, permissions::PermissionPrompt::Delegate* delegate)
    : tab_(tab), delegate_(delegate->GetWeakPtr()) {
  Questions()[tab_] = this;
  Changed(tab_);
}

PermissionQuestion::~PermissionQuestion() {
  if (auto found = Questions().find(tab_); found != Questions().end() && found->second == this) {
    Questions().erase(found);
  }
  Changed(tab_);
}

void PermissionQuestion::Answer(bc_id tab, int answer) {
  auto found = Questions().find(tab);
  if (found == Questions().end() || !found->second->delegate_) {
    return;
  }
  permissions::PermissionPrompt::Delegate& delegate = *found->second->delegate_;
  switch (answer) {
    case BC_PERMISSION_ALLOW:
      delegate.Accept(std::monostate());
      break;
    case BC_PERMISSION_BLOCK:
      delegate.Deny(std::monostate());
      break;
    case BC_PERMISSION_DISMISS:
      delegate.Dismiss(std::monostate());
      break;
  }
}

bool PermissionQuestion::Quiet(bc_id tab) {
  auto found = Questions().find(tab);
  if (found == Questions().end() || !found->second->delegate_) {
    return false;
  }
  const auto& requests = found->second->delegate_->Requests();
  return !requests.empty() &&
         std::ranges::all_of(
             requests, [](const std::unique_ptr<permissions::PermissionRequest>& request) {
               return request->GetContentSettingsType() == ContentSettingsType::NOTIFICATIONS &&
                      request->GetGestureType() ==
                          permissions::PermissionRequestGestureType::NO_GESTURE;
             });
}

bool PermissionQuestion::Pending(content::WebContents* contents) {
  permissions::PermissionRequestManager* manager =
      contents ? permissions::PermissionRequestManager::FromWebContents(contents) : nullptr;
  return manager && (manager->IsRequestInProgress() || manager->has_pending_requests());
}

void PermissionQuestion::Changed(bc_id tab) {
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&PermissionQuestion::Report, tab));
}

void PermissionQuestion::Report(bc_id tab) {
  if (!Host().tab_permission_asked) {
    return;
  }
  auto found = Questions().find(tab);
  if (found == Questions().end() || !found->second->delegate_) {
    Host().tab_permission_asked(Host().context, tab, "", nullptr, 0);
    return;
  }
  permissions::PermissionPrompt::Delegate& delegate = *found->second->delegate_;
  const std::string site = base::UTF16ToUTF8(url_formatter::FormatUrlForSecurityDisplay(
      delegate.GetRequestingOrigin(), url_formatter::SchemeDisplay::OMIT_CRYPTOGRAPHIC));
  std::vector<std::string> permissions;
  for (const std::unique_ptr<permissions::PermissionRequest>& request : delegate.Requests()) {
    permissions.push_back(base::UTF16ToUTF8(request->GetMessageTextFragment()));
  }
  std::vector<const char*> phrases;
  for (const std::string& permission : permissions) {
    phrases.push_back(permission.c_str());
  }
  Host().tab_permission_asked(Host().context, tab, site.c_str(), phrases.data(), phrases.size());
}

bool PermissionQuestion::UpdateAnchor() {
  return true;
}

permissions::PermissionPrompt::TabSwitchingBehavior PermissionQuestion::GetTabSwitchingBehavior() {
  return kDestroyPromptButKeepRequestPending;
}

permissions::PermissionPromptDisposition PermissionQuestion::GetPromptDisposition() const {
  return permissions::PermissionPromptDisposition::ANCHORED_BUBBLE;
}

bool PermissionQuestion::IsAskPrompt() const {
  return true;
}

std::optional<gfx::Rect> PermissionQuestion::GetViewBoundsInScreen() const {
  return std::nullopt;
}

std::vector<permissions::ElementAnchoredBubbleVariant> PermissionQuestion::GetPromptVariants()
    const {
  return {};
}

std::optional<permissions::feature_params::PermissionElementPromptPosition>
PermissionQuestion::GetPromptPosition() const {
  return std::nullopt;
}

}
