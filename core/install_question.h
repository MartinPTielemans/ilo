#ifndef BROWSER_CORE_INSTALL_QUESTION_H_
#define BROWSER_CORE_INSTALL_QUESTION_H_

#include <memory>

#include "browser_core/public/browser_core.h"
#include "content/public/browser/web_contents_observer.h"
#include "extensions/browser/extension_install_prompt_client.h"

class ExtensionInstallPromptShowParams;

namespace extensions {
class InstallPromptData;
}

namespace browser_core {

class InstallQuestion : public content::WebContentsObserver {
 public:
  using Result = extensions::ExtensionInstallPromptClient::Result;

  static void Ask(std::unique_ptr<ExtensionInstallPromptShowParams> show_params,
                  extensions::ExtensionInstallPromptClient::DoneCallback done,
                  std::unique_ptr<extensions::InstallPromptData> prompt);
  static void Answer(bc_id question, bool accept);
  static void WindowClosing(bc_id window);

  InstallQuestion(const InstallQuestion&) = delete;
  InstallQuestion& operator=(const InstallQuestion&) = delete;
  ~InstallQuestion() override;

 private:
  InstallQuestion(bc_id window,
                  content::WebContents* tab,
                  extensions::ExtensionInstallPromptClient::DoneCallback done,
                  std::unique_ptr<extensions::InstallPromptData> prompt);

  void WebContentsDestroyed() override;

  static void Finish(bc_id question, Result result);
  static void Changed(bc_id window);
  static void Report(bc_id window);

  const bc_id id_;
  const bc_id window_;
  extensions::ExtensionInstallPromptClient::DoneCallback done_;
  std::unique_ptr<extensions::InstallPromptData> prompt_;
};

}

#endif
