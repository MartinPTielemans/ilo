#ifndef BROWSER_CORE_EXTENSIONS_H_
#define BROWSER_CORE_EXTENSIONS_H_

#include <map>
#include <memory>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "browser_core/public/browser_core.h"
#include "chrome/browser/ui/toolbar/toolbar_actions_model.h"
#include "ui/gfx/image/image.h"

class BrowserWindowInterface;
class Profile;

namespace content {
class WebContents;
}

namespace views {
class View;
}

namespace browser_core {

class WindowActions : public ToolbarActionsModel::Observer {
 public:
  explicit WindowActions(bc_id window);
  ~WindowActions() override;

  void Show(content::WebContents* contents);

  void ShowEvery(bool every);

 private:
  class Icon;
  struct Told {
    std::string id;
    std::string title;
    gfx::Image icon;
    std::string badge;
    uint32_t badge_color;
    bool enabled;
    bool pinned;
  };

  void OnToolbarActionAdded(const ToolbarActionsModel::ActionId& id) override;
  void OnToolbarActionRemoved(const ToolbarActionsModel::ActionId& id) override;
  void OnToolbarActionUpdated(const ToolbarActionsModel::ActionId& id) override;
  void OnToolbarModelInitialized() override;
  void OnToolbarPinnedActionsChanged() override;
  void OnToolbarActionsModelShutdown() override;

  void Changed();
  void Report();

  const bc_id window_;
  base::WeakPtr<content::WebContents> contents_;
  raw_ptr<Profile> profile_ = nullptr;
  base::ScopedObservation<ToolbarActionsModel, ToolbarActionsModel::Observer> observation_{this};
  std::map<std::string, std::unique_ptr<Icon>> icons_;
  std::vector<Told> told_;
  bool every_ = false;
  bool report_posted_ = false;
  base::WeakPtrFactory<WindowActions> weak_factory_{this};
};

void ObserveExtensions(Profile* profile);

void ReportExtensions();

void SetExtensionPinned(Profile* profile, const std::string& id, bool pinned);

void ExtensionCrashTold(Profile* profile, const std::string& id);

bool TurnOnExtension(Profile* profile, const std::string& id);

bool SafeStart();

void HoldExtensionsForSafeStart(Profile* profile, size_t not_loaded);

bool RemoveExtension(Profile* profile, const std::string& id);

bool RunExtension(bc_id window,
                  BrowserWindowInterface* browser,
                  content::WebContents* contents,
                  const std::string& id,
                  views::View* anchor);

bool RunExtensionCommand(content::WebContents* contents,
                         const std::string& id,
                         const std::string& name);

}

#endif
