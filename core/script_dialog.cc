#include "browser_core/script_dialog.h"

#include <set>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/strings/utf_string_conversions.h"
#include "browser_core/page_dialog.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "components/javascript_dialogs/tab_modal_dialog_manager.h"
#include "components/javascript_dialogs/tab_modal_dialog_view.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/web_contents.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/strings/grit/ui_strings.h"

namespace browser_core {

namespace {

std::set<content::WebContents*>& RunningIn() {
  static base::NoDestructor<std::set<content::WebContents*>> running;
  return *running;
}

}

class ScriptDialog : public javascript_dialogs::TabModalDialogView {
 public:
  ScriptDialog(ScriptDialogs* owner,
               content::WebContents* contents,
               const std::u16string& title,
               content::JavaScriptDialogType type,
               const std::u16string& message,
               const std::u16string& default_text,
               content::JavaScriptDialogManager::DialogClosedCallback answered,
               base::OnceClosure force_closed)
      : owner_(owner),
        default_text_(default_text),
        answered_(std::move(answered)),
        force_closed_(std::move(force_closed)) {
    tabs::TabInterface* tab = tabs::TabInterface::MaybeGetFromContents(contents);
    if (tab && tab->CanShowModalUI()) {
      modal_ui_ = tab->ShowModalUI();
    }
    PageDialog::Words words;
    words.kind = type == content::JAVASCRIPT_DIALOG_TYPE_ALERT     ? BC_DIALOG_ALERT
                 : type == content::JAVASCRIPT_DIALOG_TYPE_CONFIRM ? BC_DIALOG_CONFIRM
                                                                   : BC_DIALOG_PROMPT;
    words.title = base::UTF16ToUTF8(title);
    words.message = base::UTF16ToUTF8(message);
    if (type == content::JAVASCRIPT_DIALOG_TYPE_PROMPT) {
      words.text = base::UTF16ToUTF8(default_text);
    }
    words.accept = l10n_util::GetStringUTF8(IDS_APP_OK);
    if (type != content::JAVASCRIPT_DIALOG_TYPE_ALERT) {
      words.cancel = l10n_util::GetStringUTF8(IDS_APP_CANCEL);
    }
    id_ = PageDialog::Ask(Tab::IdOf(contents), std::move(words),
                          base::BindOnce(&ScriptDialog::Answered, weak_factory_.GetWeakPtr()));
  }

  ScriptDialog(const ScriptDialog&) = delete;
  ScriptDialog& operator=(const ScriptDialog&) = delete;
  ~ScriptDialog() override { PageDialog::Withdraw(id_); }

  base::WeakPtr<ScriptDialog> GetWeakPtr() { return weak_factory_.GetWeakPtr(); }

  void CloseDialogWithoutCallback() override {
    answered_.Reset();
    force_closed_.Reset();
    owner_->Gone(this);
  }

  std::u16string GetUserInput() override {
    return default_text_;
  }

 private:
  void Answered(const PageDialog::Reply& reply) {
    force_closed_.Reset();
    if (answered_) {
      std::move(answered_).Run(reply.accept, reply.accept ? reply.text : std::u16string());
    }
    owner_->Gone(this);
  }

  const raw_ptr<ScriptDialogs> owner_;
  const std::u16string default_text_;
  content::JavaScriptDialogManager::DialogClosedCallback answered_;
  base::OnceClosure force_closed_;
  std::unique_ptr<tabs::ScopedTabModalUI> modal_ui_;
  bc_id id_ = 0;
  base::WeakPtrFactory<ScriptDialog> weak_factory_{this};
};

void ScriptDialogs::Attach(content::WebContents* contents) {
  contents->RemoveUserData(javascript_dialogs::TabModalDialogManager::UserDataKey());
  javascript_dialogs::TabModalDialogManager::CreateForWebContents(
      contents, std::make_unique<ScriptDialogs>(contents));
}

bool ScriptDialogs::Running(content::WebContents* contents) {
  return RunningIn().contains(contents);
}

void ScriptDialogs::Cancel(content::WebContents* contents) {
  if (auto* manager = javascript_dialogs::TabModalDialogManager::FromWebContents(contents)) {
    manager->CancelDialogs(contents, true);
  }
}

ScriptDialogs::ScriptDialogs(content::WebContents* contents) : contents_(contents) {}

ScriptDialogs::~ScriptDialogs() {
  if (running_) {
    RunningIn().erase(contents_);
  }
}

void ScriptDialogs::Gone(ScriptDialog* dialog) {
  if (dialog_.get() == dialog) {
    dialog_.reset();
  }
}

base::WeakPtr<javascript_dialogs::TabModalDialogView> ScriptDialogs::CreateNewDialog(
    content::WebContents* alerting_web_contents,
    const std::u16string& title,
    content::JavaScriptDialogType dialog_type,
    const std::u16string& message_text,
    const std::u16string& default_prompt_text,
    content::JavaScriptDialogManager::DialogClosedCallback dialog_callback,
    base::OnceClosure dialog_force_closed_callback) {
  dialog_ = std::make_unique<ScriptDialog>(this, contents_, title, dialog_type, message_text,
                                           default_prompt_text, std::move(dialog_callback),
                                           std::move(dialog_force_closed_callback));
  return dialog_->GetWeakPtr();
}

void ScriptDialogs::WillRunDialog() {
  running_ = true;
  RunningIn().insert(contents_);
}

void ScriptDialogs::DidCloseDialog() {
  running_ = false;
  RunningIn().erase(contents_);
}

void ScriptDialogs::SetTabNeedsAttention(bool attention) {
  if (attention) {
    LOG(ERROR) << "browser: tab " << Tab::IdOf(contents_) << " dialog held";
  }
}

bool ScriptDialogs::IsWebContentsForemost() {
  const std::vector<Window*> windows = Window::All();
  return !windows.empty() && Window::Showing(Tab::IdOf(contents_)) == windows.front();
}

bool ScriptDialogs::IsApp() {
  return false;
}

bool ScriptDialogs::CanShowModalUI() {
  tabs::TabInterface* tab = tabs::TabInterface::MaybeGetFromContents(contents_);
  return tab && tab->CanShowModalUI();
}

}
