#ifndef BROWSER_CORE_MINI_PLAYER_PLACE_H_
#define BROWSER_CORE_MINI_PLAYER_PLACE_H_

#include <optional>
#include <vector>

#include "base/time/time.h"
#include "ui/gfx/geometry/point.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/geometry/vector2d_f.h"

namespace browser_core {

inline constexpr int kMiniPlayerInset = 10;

inline constexpr float kMiniPlayerThrowSpeed = 350;
inline constexpr float kMiniPlayerThrowMove = 6;

inline constexpr base::TimeDelta kMiniPlayerReleaseHistory = base::Milliseconds(100);

struct MiniPlayerMove {
  base::TimeTicks when;
  gfx::Point at;

  friend bool operator==(const MiniPlayerMove&, const MiniPlayerMove&) = default;
};

class MiniPlayerMoves {
 public:
  void Window(const gfx::Point& at, base::TimeTicks when);
  void Outline(const gfx::Point& at, base::TimeTicks when);
  const std::vector<MiniPlayerMove>& moves() const { return moves_; }

 private:
  void Add(const gfx::Point& at, base::TimeTicks when);

  std::vector<MiniPlayerMove> moves_;
  bool outline_ = false;
};

gfx::Vector2dF MiniPlayerReleaseVelocity(const std::vector<MiniPlayerMove>& moves,
                                         base::TimeTicks released);

gfx::Vector2dF MiniPlayerLastMove(const std::vector<MiniPlayerMove>& moves,
                                  base::TimeTicks released);

inline constexpr int kMiniPlayerCatch = 40;

gfx::Rect FirstMiniPlayerPlace(const gfx::Size& size,
                               const std::optional<gfx::Rect>& left,
                               const gfx::Rect& work_area);

std::optional<gfx::Rect> MiniPlayerRest(const gfx::Rect& let_go,
                                        const gfx::Vector2dF& velocity,
                                        const gfx::Vector2dF& last_move,
                                        const gfx::Rect& work_area);

gfx::Vector2dF MiniPlayerSpring(const gfx::Vector2dF& offset,
                                const gfx::Vector2dF& velocity,
                                double seconds);

double MiniPlayerSettleSeconds(const gfx::Vector2dF& offset, const gfx::Vector2dF& velocity);

}

#endif
