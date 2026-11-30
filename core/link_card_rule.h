#ifndef BROWSER_CORE_LINK_CARD_RULE_H_
#define BROWSER_CORE_LINK_CARD_RULE_H_

#include <cstddef>
#include <string_view>

class GURL;

namespace browser_core {

inline constexpr int kLinkCardMaxRedirects = 5;
inline constexpr size_t kLinkCardPageCap = 1 << 20;
inline constexpr size_t kLinkCardPictureCap = 2 << 20;

bool LinkCardAsks(const GURL& url);

bool LinkCardFollows(const GURL& to, int hop);

bool LinkCardDirect(int net_error, bool found, bool direct);

bool LinkCardPage(std::string_view mime);
bool LinkCardPicture(std::string_view mime);

size_t LinkCardKeep(std::string_view read);

}

#endif
