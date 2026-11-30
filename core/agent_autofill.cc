#include "browser_core/agent_autofill.h"

#include <algorithm>
#include <memory>
#include <string>
#include <vector>

#include "base/containers/span.h"
#include "base/functional/callback_helpers.h"
#include "base/memory/raw_ptr.h"
#include "browser_core/agent_session.h"
#include "browser_core/agent_space_page.h"
#include "browser_core/host.h"
#include "browser_core/space.h"
#include "browser_core/tab.h"
#include "components/autofill/content/browser/content_autofill_driver.h"
#include "components/autofill/core/browser/form_structure.h"
#include "components/autofill/core/browser/foundations/autofill_driver.h"
#include "components/autofill/core/browser/foundations/autofill_manager.h"
#include "components/autofill/core/common/form_data.h"
#include "components/password_manager/content/browser/content_password_manager_driver.h"
#include "components/password_manager/core/browser/form_fetcher.h"
#include "components/password_manager/core/browser/password_form_cache.h"
#include "components/password_manager/core/browser/password_form_manager.h"
#include "components/password_manager/core/browser/password_manager_interface.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace browser_core {

namespace {

bool IsAgentTab(bc_id tab) {
  return AgentSpaceOf(tab) && !IsHeld(tab);
}

class Refill : public content::WebContentsUserData<Refill>,
               public content::WebContentsObserver,
               public autofill::AutofillManager::Observer {
 public:
  Refill(const Refill&) = delete;
  Refill& operator=(const Refill&) = delete;
  ~Refill() override { Stop(); }

  void Start() {
    Stop();
    content::RenderFrameHost* frame = web_contents()->GetPrimaryMainFrame();
    autofill::AutofillDriver* driver =
        autofill::ContentAutofillDriver::GetForRenderFrameHost(frame);
    if (!driver) {
      return;
    }
    manager_ = &driver->GetAutofillManager();
    manager_->AddObserver(this);
    driver->ClearFormCacheInAllFrames();
    driver->TriggerFormExtractionInAllFrames(base::DoNothing());
  }

 private:
  friend class content::WebContentsUserData<Refill>;

  explicit Refill(content::WebContents* contents)
      : content::WebContentsUserData<Refill>(*contents),
        content::WebContentsObserver(contents) {}

  void Stop() {
    if (manager_) {
      manager_->RemoveObserver(this);
      manager_ = nullptr;
    }
  }

  void OnAfterFormsSeen(autofill::AutofillManager& manager,
                        base::span<const autofill::FormGlobalId> updated_forms,
                        base::span<const autofill::FormGlobalId> removed_forms) override {
    Stop();
    content::RenderFrameHost* frame = web_contents()->GetPrimaryMainFrame();
    const autofill::LocalFrameToken main(frame->GetFrameToken().value());
    std::vector<autofill::FormData> forms;
    for (const autofill::FormGlobalId& id : updated_forms) {
      const autofill::FormStructure* form = manager.FindCachedFormById(id);
      if (!form || id.frame_token != main) {
        continue;
      }
      autofill::FormData data = form->ToFormData();
      std::vector<autofill::FormFieldData> fields = data.fields();
      std::erase_if(fields, [&](const auto& field) { return field.host_frame() != main; });
      data.set_fields(std::move(fields));
      forms.push_back(std::move(data));
    }
    auto* driver = password_manager::ContentPasswordManagerDriver::GetForRenderFrameHost(frame);
    if (driver && driver->GetPasswordManager() && !forms.empty()) {
      driver->GetPasswordManager()->OnPasswordFormsParsed(driver, forms);
    }
  }

  void OnAutofillManagerStateChanged(autofill::AutofillManager& manager,
                                     autofill::AutofillManager::LifecycleState previous,
                                     autofill::AutofillManager::LifecycleState new_state) override {
    if (new_state == autofill::AutofillManager::LifecycleState::kPendingDeletion) {
      Stop();
    }
  }

  void PrimaryPageChanged(content::Page& page) override { Stop(); }

  raw_ptr<autofill::AutofillManager> manager_ = nullptr;

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(Refill);

}

bool IsAgentTab(content::WebContents* contents) {
  const Tab* tab = contents ? Tab::FromWebContents(contents) : nullptr;
  return tab && IsAgentTab(tab->id());
}

bool SavedLoginFits(content::WebContents* contents) {
  auto* driver = contents ? password_manager::ContentPasswordManagerDriver::GetForRenderFrameHost(
                                contents->GetPrimaryMainFrame())
                          : nullptr;
  password_manager::PasswordManagerInterface* manager =
      driver ? driver->GetPasswordManager() : nullptr;
  const password_manager::PasswordFormCache* forms =
      manager ? manager->GetPasswordFormCache() : nullptr;
  if (!forms) {
    return false;
  }
  return std::ranges::any_of(
      forms->GetFormManagers(),
      [](const std::unique_ptr<password_manager::PasswordFormManager>& form) {
        return form->GetFormFetcher()->GetState() ==
                   password_manager::FormFetcher::State::WAITING ||
               !form->GetBestMatches().empty();
      });
}

bool RefuseAgentPasskey(content::WebContents* contents, bool asks) {
  const Tab* tab = contents ? Tab::FromWebContents(contents) : nullptr;
  if (!tab || !IsAgentTab(tab->id())) {
    return false;
  }
  if (!asks) {
    return true;
  }
  const bc_id id = tab->id();
  const std::string agent = AgentSpaceOf(id)->agent()->id;
  Hold(id);
  if (!EndTabSession(id, BC_AGENT_SESSION_PASSKEY) && Host().agent_session_ended) {
    Host().agent_session_ended(Host().context, agent.c_str(), id, BC_AGENT_SESSION_PASSKEY);
  }
  return false;
}

void FillForUser(bc_id tab) {
  content::WebContents* contents = Tab::FromId(tab);
  if (!contents || IsAgentTab(tab)) {
    return;
  }
  Refill::CreateForWebContents(contents);
  Refill::FromWebContents(contents)->Start();
}

}
