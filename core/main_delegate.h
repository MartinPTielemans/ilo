#ifndef BROWSER_CORE_MAIN_DELEGATE_H_
#define BROWSER_CORE_MAIN_DELEGATE_H_

#include <memory>
#include <optional>

#include "browser_core/public/browser_core.h"
#include "build/build_config.h"
#include "chrome/app/chrome_main_delegate.h"

namespace browser_core {

class UtilityClient;

int Run(int argc, const char** argv, const bc_host& host);

void Quit();

void Restart();

class MainDelegate : public ChromeMainDelegate {
 public:
  explicit MainDelegate(const StartupTimestamps& timestamps);
  ~MainDelegate() override;

 protected:
  std::optional<int> BasicStartupComplete() override;
  void PreSandboxStartup() override;
#if BUILDFLAG(IS_LINUX)
  void ZygoteForked() override;
#endif
#if BUILDFLAG(IS_MAC)
  std::optional<int> PreBrowserMain() override;
#else
  std::optional<int> PostEarlyInitialization(InvokedIn invoked_in) override;
#endif
  content::ContentClient* CreateContentClient() override;
  content::ContentBrowserClient* CreateContentBrowserClient() override;
  content::ContentUtilityClient* CreateContentUtilityClient() override;

 private:
  std::unique_ptr<UtilityClient> utility_client_;
};

}

#endif
