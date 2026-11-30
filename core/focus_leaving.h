#ifndef BROWSER_CORE_FOCUS_LEAVING_H_
#define BROWSER_CORE_FOCUS_LEAVING_H_

#include <memory>

namespace content {
class WebContents;
class WebContentsViewDelegate;
}

namespace browser_core {

std::unique_ptr<content::WebContentsViewDelegate> AnswerFocusLeaving(
    content::WebContents* contents,
    std::unique_ptr<content::WebContentsViewDelegate> chrome);

bool FocusLeftPage(content::WebContents* contents, bool reverse);

}

#endif
