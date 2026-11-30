#ifndef BROWSER_CORE_AGENT_DOWNLOAD_HOLD_H_
#define BROWSER_CORE_AGENT_DOWNLOAD_HOLD_H_

#include <cstdint>
#include <string>

#include "base/functional/callback.h"

namespace download {
class DownloadItem;
}

namespace browser_core {

void MarkAgentDownload(download::DownloadItem* item, std::string agent, uint64_t tab);
bool AgentDownloadOf(download::DownloadItem* item, std::string* agent, uint64_t* tab);
void ForgetAgentDownload(download::DownloadItem* item);

bool ResolvedToPause(download::DownloadItem* item);
void PauseHeld(download::DownloadItem* item);

bool HoldCompletion(download::DownloadItem* item, base::OnceClosure again);

void AllowAgentDownload(download::DownloadItem* item);
void RefuseAgentDownload(download::DownloadItem* item);

}

#endif
