#ifndef BROWSER_CORE_LINK_CARD_H_
#define BROWSER_CORE_LINK_CARD_H_

#include <cstdint>
#include <string>

#include "browser_core/public/browser_core.h"

namespace browser_core {

uint64_t StartLinkCard(bc_id tab);

void AskLinkCardPicture(uint64_t card, const std::string& url);

void CancelLinkCard(uint64_t card);

}

#endif
