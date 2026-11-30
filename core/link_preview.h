#ifndef BROWSER_CORE_LINK_PREVIEW_H_
#define BROWSER_CORE_LINK_PREVIEW_H_

namespace content {
class NavigationThrottleRegistry;
}

namespace browser_core {

void AddLinkPreviewThrottle(content::NavigationThrottleRegistry& registry);

}

#endif
