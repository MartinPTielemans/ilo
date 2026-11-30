#ifndef BROWSER_CORE_OPEN_APP_DIALOG_H_
#define BROWSER_CORE_OPEN_APP_DIALOG_H_

#include <optional>
#include <string>

#include "base/memory/weak_ptr.h"
#include "browser_core/page_dialog.h"
#include "content/public/browser/weak_document_ptr.h"
#include "content/public/browser/web_contents_observer.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace browser_core {

class OpenAppDialog : public content::WebContentsObserver {
 public:
  static void Ask(const GURL& url,
                  content::WebContents* web_contents,
                  const std::optional<url::Origin>& initiating_origin,
                  content::WeakDocumentPtr initiator_document,
                  const std::u16string& program_name);

  static bool MayOpen(content::WebContents* contents);

  OpenAppDialog(const OpenAppDialog&) = delete;
  OpenAppDialog& operator=(const OpenAppDialog&) = delete;

 private:
  OpenAppDialog(content::WebContents* web_contents,
                const GURL& url,
                const std::optional<url::Origin>& initiating_origin,
                content::WeakDocumentPtr initiator_document);
  ~OpenAppDialog() override;

  void Answered(const PageDialog::Reply& reply);

  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void WebContentsDestroyed() override;

  const GURL url_;
  const std::optional<url::Origin> initiating_origin_;
  const content::WeakDocumentPtr initiator_document_;
  bc_id id_ = 0;
  base::WeakPtrFactory<OpenAppDialog> weak_factory_{this};
};

}

#endif
