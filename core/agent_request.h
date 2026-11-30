#ifndef BROWSER_CORE_AGENT_REQUEST_H_
#define BROWSER_CORE_AGENT_REQUEST_H_

#include <cstdint>
#include <string>

#include "browser_core/public/browser_core.h"

namespace content {
class WebContents;
}

namespace browser_core {

void SendAgentRequest(content::WebContents& contents,
                      uint64_t request,
                      std::string method,
                      const std::string& url,
                      const std::string& headers,
                      std::string body);

void RefuseAgentRequest(uint64_t request,
                        std::string why,
                        bc_agent_failure failure = BC_AGENT_FAILURE_NONE);

}

#endif
