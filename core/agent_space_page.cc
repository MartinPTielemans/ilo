#include "browser_core/agent_space_page.h"

#include "browser_core/agent_session.h"
#include "browser_core/extension_tracking.mojom.h"
#include "browser_core/space.h"
#include "browser_core/tab.h"
#include "content/public/browser/back_forward_cache.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "mojo/public/cpp/bindings/associated_remote.h"
#include "third_party/blink/public/common/associated_interfaces/associated_interface_provider.h"

namespace browser_core {

const Space* AgentSpaceOf(bc_id tab) {
  const Space* space = Space::Holding(tab);
  return space && space->agent() ? space : nullptr;
}

agent_space_rule::Tab RuleTabOf(content::WebContents* contents) {
  const Tab* tab = contents ? Tab::FromWebContents(contents->GetOutermostWebContents()) : nullptr;
  if (!tab) {
    return {};
  }
  return {.agents = AgentSpaceOf(tab->id()) != nullptr, .held = IsHeld(tab->id())};
}

bool RefusesInAgentSpace(agent_space_rule::Ask ask, content::WebContents* contents) {
  return agent_space_rule::Refuses(ask, RuleTabOf(contents));
}

bool RefusesInAgentSpace(agent_space_rule::Ask ask, content::RenderFrameHost* frame) {
  return RefusesInAgentSpace(ask, content::WebContents::FromRenderFrameHost(frame));
}

void TrackExtensionScriptsAsItsSpaceSays(bc_id tab) {
  content::WebContents* contents = Tab::FromId(tab);
  if (!contents) {
    return;
  }
  const bool tracked = RuleTabOf(contents).agents;
  contents->GetController().GetBackForwardCache().Flush();
  contents->ForEachRenderFrameHost([tracked](content::RenderFrameHost* frame) {
    if (!frame->IsRenderFrameLive()) {
      return;
    }
    mojo::AssociatedRemote<mojom::ExtensionTracking> agent;
    frame->GetRemoteAssociatedInterfaces()->GetInterface(&agent);
    agent->Track(tracked);
  });
}

}
