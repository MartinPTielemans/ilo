#ifndef BROWSER_CORE_DEVICE_CHOOSER_H_
#define BROWSER_CORE_DEVICE_CHOOSER_H_

#include <memory>
#include <string>

#include "base/functional/callback_forward.h"
#include "base/memory/weak_ptr.h"
#include "browser_core/public/browser_core.h"
#include "components/permissions/chooser_controller.h"
#include "content/public/browser/web_contents_observer.h"

namespace content {
class RenderFrameHost;
}

namespace browser_core {

class DeviceChooser : public permissions::ChooserController::View,
                      public content::WebContentsObserver {
 public:
  static base::OnceClosure Show(content::RenderFrameHost* owner,
                                std::unique_ptr<permissions::ChooserController> controller);
  static void Choose(bc_id tab, const char* id);
  static void Cancel(bc_id tab);
  static void Scan(bc_id tab);
  static void Settings(bc_id tab);

  DeviceChooser(const DeviceChooser&) = delete;
  DeviceChooser& operator=(const DeviceChooser&) = delete;
  ~DeviceChooser() override;

 private:
  DeviceChooser(content::WebContents* contents,
                bc_id tab,
                int kind,
                std::unique_ptr<permissions::ChooserController> controller);

  static void End(bc_id tab,
                  const DeviceChooser* chooser,
                  base::OnceCallback<void(permissions::ChooserController*)> answer);

  void OnOptionsInitialized() override;
  void OnOptionAdded(size_t index) override;
  void OnOptionRemoved(size_t index) override;
  void OnOptionUpdated(size_t index) override;
  void OnAdapterEnabledChanged(bool enabled) override;
  void OnAdapterAuthorizationChanged(bool authorized) override;
  void OnRefreshStateChanged(bool refreshing) override;

  void PrimaryPageChanged(content::Page& page) override;
  void WebContentsDestroyed() override;

  std::string IdOf(size_t index) const;
  int ScanState() const;

  void ReportSoon();
  void Report();
  static void ReportEnded(bc_id tab);

  const bc_id tab_;
  const int kind_;
  const std::string site_;
  std::unique_ptr<permissions::ChooserController> controller_;
  bool initialized_ = false;
  bool refreshing_ = true;
  bool adapter_off_ = false;
  bool unauthorized_ = false;
  bool reporting_ = false;
  base::WeakPtrFactory<DeviceChooser> weak_factory_{this};
};

}

#endif
