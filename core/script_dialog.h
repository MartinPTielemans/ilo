#ifndef BROWSER_CORE_SCRIPT_DIALOG_H_
#define BROWSER_CORE_SCRIPT_DIALOG_H_

#include <memory>
#include <string>

#include "base/memory/raw_ptr.h"
#include "components/javascript_dialogs/tab_modal_dialog_manager_delegate.h"

namespace content {
class WebContents;
}

namespace browser_core {

class ScriptDialog;

class ScriptDialogs : public javascript_dialogs::TabModalDialogManagerDelegate {
 public:
  static void Attach(content::WebContents* contents);
  static void Cancel(content::WebContents* contents);
  static bool Running(content::WebContents* contents);

  explicit ScriptDialogs(content::WebContents* contents);
  ScriptDialogs(const ScriptDialogs&) = delete;
  ScriptDialogs& operator=(const ScriptDialogs&) = delete;
  ~ScriptDialogs() override;

  void Gone(ScriptDialog* dialog);

  base::WeakPtr<javascript_dialogs::TabModalDialogView> CreateNewDialog(
      content::WebContents* alerting_web_contents,
      const std::u16string& title,
      content::JavaScriptDialogType dialog_type,
      const std::u16string& message_text,
      const std::u16string& default_prompt_text,
      content::JavaScriptDialogManager::DialogClosedCallback dialog_callback,
      base::OnceClosure dialog_force_closed_callback) override;
  void WillRunDialog() override;
  void DidCloseDialog() override;
  void SetTabNeedsAttention(bool attention) override;
  bool IsWebContentsForemost() override;
  bool IsApp() override;
  bool CanShowModalUI() override;

 private:
  const raw_ptr<content::WebContents> contents_;
  std::unique_ptr<ScriptDialog> dialog_;
  bool running_ = false;
};

}

#endif
