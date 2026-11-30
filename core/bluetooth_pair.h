#ifndef BROWSER_CORE_BLUETOOTH_PAIR_H_
#define BROWSER_CORE_BLUETOOTH_PAIR_H_

#include <optional>
#include <string>

#include "base/functional/callback.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/bluetooth_delegate.h"
#include "content/public/browser/web_contents_observer.h"

namespace content {
class RenderFrameHost;
}

namespace browser_core {

class BluetoothPair : public content::WebContentsObserver {
 public:
  using Answer = base::OnceCallback<void(std::optional<std::string> pin)>;

  static void Show(content::RenderFrameHost* frame,
                   const std::u16string& device,
                   content::BluetoothDelegate::PairPromptCallback callback,
                   content::BluetoothDelegate::PairingKind kind,
                   const std::optional<std::u16string>& passkey);
  static void Pair(bc_id tab, const char* pin);
  static void Cancel(bc_id tab);
  static void ShowForTesting(bc_id tab, int kind);

  BluetoothPair(const BluetoothPair&) = delete;
  BluetoothPair& operator=(const BluetoothPair&) = delete;
  ~BluetoothPair() override;

 private:
  BluetoothPair(content::WebContents* contents,
                bc_id tab,
                std::string device,
                int kind,
                std::optional<std::string> passkey,
                Answer answer);

  static void Ask(content::WebContents* contents,
                  std::string device,
                  int kind,
                  std::optional<std::string> passkey,
                  Answer answer);
  static void End(bc_id tab, std::optional<std::string> pin);

  void PrimaryPageChanged(content::Page& page) override;
  void WebContentsDestroyed() override;

  const bc_id tab_;
  const std::string device_;
  const int kind_;
  const std::optional<std::string> passkey_;
  Answer answer_;
};

}

#endif
