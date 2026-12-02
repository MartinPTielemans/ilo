#ifndef BROWSER_CORE_LEAVE_DIALOG_H_
#define BROWSER_CORE_LEAVE_DIALOG_H_

#include <memory>
#include <string>

#include "base/memory/weak_ptr.h"
#include "browser_core/page_dialog.h"
#include "components/javascript_dialogs/app_modal_dialog_view.h"

namespace content {
class WebContents;
}

namespace javascript_dialogs {
class AppModalDialogController;
}

namespace browser_core {

class LeaveDialog : public javascript_dialogs::AppModalDialogView {
 public:
  static void Install();
  static void Withdraw(content::WebContents* contents);
  static bool Asking(content::WebContents* contents);

  explicit LeaveDialog(std::unique_ptr<javascript_dialogs::AppModalDialogController> controller);
  LeaveDialog(const LeaveDialog&) = delete;
  LeaveDialog& operator=(const LeaveDialog&) = delete;
  ~LeaveDialog() override;

  void ShowAppModalDialog() override;
  void ActivateAppModalDialog() override;
  void CloseAppModalDialog() override;
  void AcceptAppModalDialog() override;
  void CancelAppModalDialog() override;
  bool IsShowing() const override;

 private:
  enum class Answer { kAccept, kCancel, kClose };

  static void AskedLate(content::WebContents* contents);
  bool AnswerPosted() const;
  void Answered(const PageDialog::Reply& reply);
  void Finish(Answer answer, const std::u16string& text, bool suppress);

  std::unique_ptr<javascript_dialogs::AppModalDialogController> controller_;
  bc_id id_ = 0;
  bool showing_ = false;
  base::WeakPtrFactory<LeaveDialog> weak_factory_{this};
};

}

#endif
