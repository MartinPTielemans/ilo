#ifndef BROWSER_CORE_TILE_H_
#define BROWSER_CORE_TILE_H_

#include "browser_core/public/browser_core.h"
#include "ui/gfx/geometry/rect.h"

namespace browser_core::tiles {

bool Show(bc_id tab, void* view, const gfx::Rect& frame, double corner_radius, bool takes_wheel);

void End(bc_id tab);

bool TakenByWindow(bc_id tab);

void PlacedByWindow(bc_id tab);

void EndTile(bc_id tab);

void ShowInCard(bc_id tab);

void PageViewChanged(bc_id tab);

void DialogComing();

bool Holds(bc_id tab);

bool KeepsCrashed(bc_id tab);

void Died(bc_id tab, bool died);

}

#endif
