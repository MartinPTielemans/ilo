#ifndef BROWSER_CORE_EXTENSION_TRACKING_AGENT_H_
#define BROWSER_CORE_EXTENSION_TRACKING_AGENT_H_

namespace content {
class RenderFrame;
}

namespace browser_core {

void CreateExtensionTrackingAgent(content::RenderFrame* frame);

}

#endif
