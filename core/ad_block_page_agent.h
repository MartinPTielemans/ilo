#ifndef BROWSER_CORE_AD_BLOCK_PAGE_AGENT_H_
#define BROWSER_CORE_AD_BLOCK_PAGE_AGENT_H_

#include <cstdint>

namespace content {
class RenderFrame;
}

namespace browser_core {

void CreateAdBlockPageAgent(content::RenderFrame* frame, int32_t world);

void RunAdBlockScriptsAtDocumentStart(content::RenderFrame* frame);

}

#endif
