#ifndef BROWSER_CORE_DRM_REQUEST_H_
#define BROWSER_CORE_DRM_REQUEST_H_

#include "content/public/browser/render_frame_host.h"
#include "mojo/public/cpp/bindings/binder_map.h"

namespace content {
class WebContents;
}

namespace browser_core {

void PopulateFrameBinders(mojo::BinderMapWithContext<content::RenderFrameHost*>* map);

void ForgetMediaUnsupported(content::WebContents* contents);

void MovedPageCommitted(content::WebContents* contents);

bool MediaUnsupported(content::WebContents* contents);

void CloseMediaNote(content::WebContents* contents);

}

#endif
