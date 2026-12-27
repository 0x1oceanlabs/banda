package so.banda.page

import org.junit.Assert.assertEquals
import org.junit.Test

class PageDragTest {
  private val holds = mutableListOf<Boolean>()
  private val drag = PageDrag(8) { holds.add(it) }

  @Test fun readingKeepsThePageThroughSidewaysDrift() {
    for (dy in listOf(-20f, 20f)) {
      drag.start(100f, 100f)
      drag.move(106f, 99f)
      drag.move(112f, 100f + dy)
      drag.move(220f, 100f)
      assertEquals(listOf(true), holds)
      drag.end()
      assertEquals(listOf(true, false), holds)
      holds.clear()
    }
  }

  @Test fun onlyAClearSwipeBackHandsOffOnce() {
    drag.start(100f, 100f)
    drag.move(120f, 90f)
    drag.end()
    drag.start(100f, 100f)
    drag.move(40f, 100f)
    drag.end()
    drag.start(100f, 100f)
    drag.move(108f, 99f)
    assertEquals(listOf(true, false, true, false, true), holds)
    drag.move(122f, 108f)
    drag.move(150f, 109f)
    assertEquals(listOf(true, false, true, false, true, false), holds)
  }

  @Test fun aSecondFingerCanStillKeepThePageBeforeThePagerIntercepts() {
    drag.start(0f, 0f)
    drag.move(90f, 0f)
    drag.keep()
    drag.move(120f, 0f)
    assertEquals(listOf(true, false, true), holds)
    drag.end()
    drag.start(0f, 0f)
    drag.keep()
    drag.move(90f, 0f)
    assertEquals(true, holds.last())
  }
}
