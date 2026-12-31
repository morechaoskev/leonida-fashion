/**
 * How big everything is. A part of the menu is laid out in its own units and then made larger or smaller as a whole, the
 * way the player likes it. The panel is narrow and nearly as high as the screen, like a phone.
 */
class Fit {
	/** How many times larger the panel and the cards are drawn. */
	public static var zoom = 1.0;
	public static var card = 1.1;
	/** How far they are from the upper and lower edge of the screen, and from its sides. */
	public static var gap = 30.0;
	public static var left = 32.0;

	/** The panel, and how wide what is on it is. */
	public static inline var w = 620.0;
	public static inline var h = 1020.0;
	public static inline var row = 572.0;
	/** The rows of a page of settings and how far apart they are. */
	public static inline var rows = 10;
	public static inline var step = 58.0;
	/** The icons of all other pages: how many side by side, how many in all, and how far apart. */
	public static inline var columns = 4;
	public static inline var cells = 16;
	public static inline var cellW = 143.0;
	public static inline var cellH = 140.0;
	/** Where its parts are, from the top. */
	public static inline var title = 22.0;
	public static inline var emblem = 106.0;
	public static inline var head = 154.0;
	public static inline var board = 531.0;
	public static inline var dots = 806.0;
	public static inline var about = 813.0;
	public static inline var tabs = 860.0;
	public static inline var keys = 941.0;
	/** How far apart the lines of keys are. */
	public static inline var keyStep = 34.0;

	/** `size`: 0 small, 1 medium, 2 large. The panel is always in the middle between the upper and the lower edge. */
	public static function take(size:Int) {
		zoom = size == 0 ? 0.8 : (size == 1 ? 0.9 : 1.0);
		card = size == 0 ? 0.88 : (size == 1 ? 1.0 : 1.1);
		gap = (1080 - h * zoom) / 2;
		left = 32 + (1 - zoom) * 60;
	}
}
