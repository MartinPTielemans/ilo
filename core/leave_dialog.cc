#include "browser_core/leave_dialog.h"

#include <algorithm>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/strings/utf_string_conversions.h"
#include "browser_core/script_dialog.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "build/build_config.h"
#include "components/javascript_dialogs/app_modal_dialog_controller.h"
#include "components/javascript_dialogs/app_modal_dialog_manager.h"
#include "components/javascript_dialogs/app_modal_dialog_queue.h"
#include "components/strings/grit/components_strings.h"
#include "content/public/browser/web_contents.h"
#include "ui/base/l10n/l10n_util.h"
#include "ui/strings/grit/ui_strings.h"

#if BUILDFLAG(IS_MAC)
#include "chrome/browser/chrome_browser_application_mac.h"
#endif

namespace browser_core {

namespace {

using Factory = javascript_dialogs::AppModalDialogManager::AppModalViewFactory;

Factory& ChromeFactory() {
  static base::NoDestructor<Factory> factory;
  return *factory;
}

javascript_dialogs::AppModalDialogView* Create(
    std::unique_ptr<javascript_dialogs::AppModalDialogController> controller) {
  content::WebContents* contents = controller->web_contents();
  if (!contents || !Tab::FromWebContents(contents)) {
    return ChromeFactory().Run(std::move(controller));
  }
  return new LeaveDialog(std::move(controller));
}

}

void LeaveDialog::Install() {
  javascript_dialogs::AppModalDialogManager* manager =
      javascript_dialogs::AppModalDialogManager::GetInstance();
  ChromeFactory() = *manager->view_factory();
  manager->SetNativeDialogFactory(base::BindRepeating(&Create));
}

void LeaveDialog::Withdraw(content::WebContents* contents) {
  javascript_dialogs::AppModalDialogQueue* queue =
      javascript_dialogs::AppModalDialogQueue::GetInstance();
  const auto asks = [contents](javascript_dialogs::AppModalDialogController* dialog) {
    return dialog && dialog->web_contents() == contents && dialog->is_before_unload_dialog() &&
           dialog->IsValid();
  };
  std::vector<base::WeakPtr<javascript_dialogs::AppModalDialogController>> queued;
  for (const auto& dialog : *queue) {
    if (asks(dialog.get())) {
      queued.push_back(dialog->GetWeakPtr());
    }
  }
  for (const auto& dialog : queued) {
    if (dialog) {
      AskedLate(contents);
      dialog->Invalidate();
    }
  }
  javascript_dialogs::AppModalDialogController* active = queue->active_dialog();
  if (asks(active) && !static_cast<LeaveDialog*>(active->view())->AnswerPosted()) {
    AskedLate(contents);
    active->Invalidate();
  }
}

bool LeaveDialog::Asking(content::WebContents* contents) {
  javascript_dialogs::AppModalDialogQueue* queue =
      javascript_dialogs::AppModalDialogQueue::GetInstance();
  const auto asks = [contents](javascript_dialogs::AppModalDialogController* dialog) {
    return dialog && dialog->web_contents() == contents && dialog->IsValid();
  };
  return ScriptDialogs::Running(contents) || asks(queue->active_dialog()) ||
         std::ranges::any_of(*queue, [&asks](const auto& dialog) { return asks(dialog.get()); });
}

void LeaveDialog::AskedLate(content::WebContents* contents) {
  LOG(ERROR) << "browser: late leave question from page " << Tab::IdOf(contents);
}

LeaveDialog::LeaveDialog(std::unique_ptr<javascript_dialogs::AppModalDialogController> controller)
    : controller_(std::move(controller)) {}

LeaveDialog::~LeaveDialog() {
  PageDialog::Withdraw(id_);
}

void LeaveDialog::ShowAppModalDialog() {
  content::WebContents* contents = controller_->web_contents();
  if (controller_->is_before_unload_dialog() &&
      Tab::FromWebContents(contents)->may_ask_after_close()) {
    AskedLate(contents);
    controller_->Invalidate();
    return;
  }
  showing_ = true;
  const bc_id tab = Tab::IdOf(contents);
  if (!Window::Showing(tab)) {
    const std::vector<Window*> windows = Window::All();
    if (!windows.empty()) {
      windows.front()->Select(tab);
    }
  }
  PageDialog::Words words;
  words.title = base::UTF16ToUTF8(controller_->title());
  words.message = base::UTF16ToUTF8(controller_->message_text());
  words.accept = l10n_util::GetStringUTF8(IDS_APP_OK);
  if (controller_->is_before_unload_dialog()) {
    words.kind = BC_DIALOG_LEAVE;
    words.accept = l10n_util::GetStringUTF8(controller_->is_reload()
                                                ? IDS_BEFORERELOAD_MESSAGEBOX_OK_BUTTON_LABEL
                                                : IDS_BEFOREUNLOAD_MESSAGEBOX_OK_BUTTON_LABEL);
    words.cancel = "Stay";
  } else {
    switch (controller_->javascript_dialog_type()) {
      case content::JAVASCRIPT_DIALOG_TYPE_ALERT:
        words.kind = BC_DIALOG_ALERT;
        break;
      case content::JAVASCRIPT_DIALOG_TYPE_CONFIRM:
        words.kind = BC_DIALOG_CONFIRM;
        words.cancel = l10n_util::GetStringUTF8(IDS_APP_CANCEL);
        break;
      case content::JAVASCRIPT_DIALOG_TYPE_PROMPT:
        words.kind = BC_DIALOG_PROMPT;
        words.text = base::UTF16ToUTF8(controller_->default_prompt_text());
        words.cancel = l10n_util::GetStringUTF8(IDS_APP_CANCEL);
        break;
    }
  }
  if (controller_->display_suppress_checkbox()) {
    words.check = l10n_util::GetStringUTF8(IDS_JAVASCRIPT_MESSAGEBOX_SUPPRESS_OPTION);
  }
  id_ = PageDialog::Ask(tab, std::move(words),
                        base::BindOnce(&LeaveDialog::Answered, weak_factory_.GetWeakPtr()));
}

void LeaveDialog::ActivateAppModalDialog() {}

void LeaveDialog::CloseAppModalDialog() {
  Finish(Answer::kClose, std::u16string(), false);
}

void LeaveDialog::AcceptAppModalDialog() {
  Finish(Answer::kAccept, controller_->default_prompt_text(), false);
}

void LeaveDialog::CancelAppModalDialog() {
  Finish(Answer::kCancel, std::u16string(), false);
}

bool LeaveDialog::IsShowing() const {
  return showing_;
}

bool LeaveDialog::AnswerPosted() const {
  return id_ && !PageDialog::Unanswered(id_);
}

void LeaveDialog::Answered(const PageDialog::Reply& reply) {
  id_ = 0;
  Finish(reply.accept ? Answer::kAccept : Answer::kCancel, reply.text, reply.checked);
}

void LeaveDialog::Finish(Answer answer, const std::u16string& text, bool suppress) {
  Tab* tab = Tab::FromWebContents(controller_->web_contents());
  if (answer == Answer::kAccept && controller_->is_before_unload_dialog() && tab) {
    tab->LeaveAccepted();
  }
  switch (answer) {
    case Answer::kAccept:
      controller_->OnAccept(text, suppress);
      break;
    case Answer::kCancel:
#if BUILDFLAG(IS_MAC)
      if (controller_->is_before_unload_dialog()) {
        chrome_browser_application_mac::CancelTerminate();
      }
#endif
      controller_->OnCancel(suppress);
      break;
    case Answer::kClose:
      controller_->OnClose();
      break;
  }
  delete this;
}

}
