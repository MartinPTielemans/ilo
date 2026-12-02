#include "browser_core/extension_tracking_agent.h"

#include <utility>

#include "base/functional/bind.h"
#include "browser_core/extension_tracking.mojom.h"
#include "content/public/renderer/render_frame.h"
#include "content/public/renderer/render_frame_observer.h"
#include "mojo/public/cpp/bindings/associated_receiver_set.h"
#include "mojo/public/cpp/bindings/pending_associated_receiver.h"
#include "third_party/blink/public/common/associated_interfaces/associated_interface_registry.h"
#include "third_party/blink/public/web/web_local_frame.h"

namespace browser_core {

namespace {

class ExtensionTrackingAgent : public content::RenderFrameObserver,
                               public mojom::ExtensionTracking {
 public:
  explicit ExtensionTrackingAgent(content::RenderFrame* frame)
      : content::RenderFrameObserver(frame) {
    frame->GetAssociatedInterfaceRegistry()->AddInterface<mojom::ExtensionTracking>(
        base::BindRepeating(&ExtensionTrackingAgent::Bind, base::Unretained(this)));
  }
  ExtensionTrackingAgent(const ExtensionTrackingAgent&) = delete;
  ExtensionTrackingAgent& operator=(const ExtensionTrackingAgent&) = delete;
  ~ExtensionTrackingAgent() override = default;

  void Track(bool tracked) override {
    render_frame()->GetWebFrame()->SetExtensionScriptTracking(tracked);
  }

  void OnDestruct() override { delete this; }

 private:
  void Bind(mojo::PendingAssociatedReceiver<mojom::ExtensionTracking> receiver) {
    receivers_.Add(this, std::move(receiver));
  }

  mojo::AssociatedReceiverSet<mojom::ExtensionTracking> receivers_;
};

}

void CreateExtensionTrackingAgent(content::RenderFrame* frame) {
  new ExtensionTrackingAgent(frame);
}

}
