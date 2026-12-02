#ifndef BROWSER_CORE_AGENT_SPACE_PAGE_H_
#define BROWSER_CORE_AGENT_SPACE_PAGE_H_

#include "browser_core/agent_space_rule.h"
#include "browser_core/public/browser_core.h"

namespace content {
class RenderFrameHost;
class WebContents;
}

namespace browser_core {

class Space;

const Space* AgentSpaceOf(bc_id tab);

agent_space_rule::Tab RuleTabOf(content::WebContents* contents);

bool RefusesInAgentSpace(agent_space_rule::Ask ask, content::WebContents* contents);
bool RefusesInAgentSpace(agent_space_rule::Ask ask, content::RenderFrameHost* frame);

void TrackExtensionScriptsAsItsSpaceSays(bc_id tab);

}

#endif
