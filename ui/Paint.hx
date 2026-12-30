import flash.display.GradientType;
import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.geom.Matrix;

/**
 * Colors and shapes. Round corners are drawn as short straight lines: only `moveTo`, `lineTo` and
 * fills, which every movie of this game gets along with.
 */
class Paint {
	public static inline var TEXT = 0xFFFFFF;
	public static inline var SOFT = 0xE6E6EE;
	public static inline var MUTED = 0xB4B6C2;
	/** Text on something bright. */
	public static inline var INK = 0x0B0B12;
	public static inline var PINK = 0xFF5FB0;
	public static inline var VIOLET = 0xA57BFF;
	public static inline var BLUE = 0x45B6FF;
	public static inline var MINT = 0x6FF0AC;
	public static inline var GOLD = 0xFFD60A;

	/** The colors of the mod, from left to right. */
	static var DAWN:Array<UInt> = [PINK, VIOLET, BLUE];
	static var THIRDS = [0, 122, 255];

	/** A quarter of a circle: how far along it is at each of its points. */
	static var CIRCLE = [0.0, 0.1951, 0.3827, 0.5556, 0.7071, 0.8315, 0.9239, 0.9808, 1.0];
	/** The corner of an iPhone: it starts earlier and turns more softly than a circle. */
	static var SMOOTH = [0.0, 0.2646, 0.4038, 0.5133, 0.6048, 0.6829, 0.7503, 0.8085, 0.8585, 0.9009, 0.9359, 0.9636, 0.9838, 0.996, 1.0];
	/** How much earlier. */
	static inline var REACH = 1.5287;

	/** The one that is drawn now. */
	static var arc = CIRCLE;

	/** Chooses the corner for a box; returns how far it reaches. What is as round as can be stays a circle. */
	static function reach(w:Float, h:Float, r:Float):Float {
		var far = r * REACH;
		var smooth = far <= Math.min(w, h) / 2 + 0.01;
		arc = smooth ? SMOOTH : CIRCLE;
		return smooth ? far : r;
	}

	/** One corner around `cx, cy`, from the point (`ax`, `ay`) to (`bx`, `by`), both one unit away. */
	static function corner(g:Graphics, cx:Float, cy:Float, ax:Float, ay:Float, bx:Float, by:Float) {
		var n = arc.length - 1;
		for (i in 0...n + 1) g.lineTo(cx + ax * arc[n - i] + bx * arc[i], cy + ay * arc[n - i] + by * arc[i]);
	}

	/** The way around a rounded box, starting and ending at the left end of its top edge. */
	static function around(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		corner(g, x + w - r, y + r, 0, -r, r, 0);
		corner(g, x + w - r, y + h - r, r, 0, 0, r);
		corner(g, x + r, y + h - r, 0, r, -r, 0);
		corner(g, x + r, y + r, -r, 0, 0, -r);
	}

	/** The same way backwards. */
	static function back(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		corner(g, x + r, y + r, 0, -r, -r, 0);
		corner(g, x + r, y + h - r, -r, 0, 0, r);
		corner(g, x + w - r, y + h - r, 0, r, r, 0);
		corner(g, x + w - r, y + r, r, 0, 0, -r);
		g.lineTo(x + r, y);
	}

	/** A rounded box in the color that was begun. */
	public static function shape(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		var q = reach(w, h, r);
		g.moveTo(x + q, y);
		around(g, x, y, w, h, q);
		g.endFill();
	}

	/** Once around outside, once back inside. */
	static function ring(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float) {
		var q = reach(w, h, r);
		g.moveTo(x + q, y);
		around(g, x, y, w, h, q);
		g.lineTo(x + q, y + t);
		back(g, x + t, y + t, w - 2 * t, h - 2 * t, q - t);
		g.lineTo(x + q, y);
		g.endFill();
	}

	/** Fills what is drawn next with colors side by side, or one above the other (`down`). */
	public static function pour(g:Graphics, x:Float, y:Float, w:Float, h:Float, colors:Array<UInt>, alphas:Array<Float>, at:Array<Int>, down:Bool) {
		var m = new Matrix();
		m.createGradientBox(w, h, down ? 1.5708 : 0, x, y);
		g.beginGradientFill(GradientType.LINEAR, colors, alphas, at, m);
	}

	/** A rounded box. */
	public static function box(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, color:Int, alpha:Float) {
		g.beginFill(color, alpha);
		shape(g, x, y, w, h, r);
	}

	public static function dot(g:Graphics, cx:Float, cy:Float, r:Float, color:Int) {
		box(g, cx - r, cy - r, r * 2, r * 2, r, color, 1);
	}

	/** A rounded box from one color to another. */
	public static function blend(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, c1:Int, a1:Float, c2:Int, a2:Float, down:Bool) {
		pour(g, x, y, w, h, [c1, c2], [a1, a2], [0, 255], down);
		shape(g, x, y, w, h, r);
	}

	/** Begins a fill in the colors of the mod. */
	public static function dawnFill(g:Graphics, x:Float, y:Float, w:Float, h:Float) {
		pour(g, x, y, w, h, DAWN, [1.0, 1.0, 1.0], THIRDS, false);
	}

	/** A rounded box in the colors of the mod. */
	public static function dawn(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, alpha:Float, down:Bool) {
		pour(g, x, y, w, h, DAWN, [alpha, alpha, alpha], THIRDS, down);
		shape(g, x, y, w, h, r);
	}

	/** The outline of a rounded box. */
	public static function edge(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, color:Int, alpha:Float) {
		g.beginFill(color, alpha);
		ring(g, x, y, w, h, r, t);
	}

	public static function dawnEdge(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, alpha:Float) {
		pour(g, x, y, w, h, DAWN, [alpha, alpha, alpha], THIRDS, false);
		ring(g, x, y, w, h, r, t);
	}

	/** The outline of a box with light from above: how bright it is at the top, on the sides and at the bottom. */
	public static function rim(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, top:Float, side:Float, low:Float) {
		pour(g, x, y, w, h, [0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF], [top, side, side, low], [0, 70, 200, 255], true);
		ring(g, x, y, w, h, r, t);
	}

	public static function mix(a:Int, b:Int, t:Float):Int {
		return part(a, b, t, 16) | part(a, b, t, 8) | part(a, b, t, 0);
	}

	static function part(a:Int, b:Int, t:Float, at:Int):Int {
		var from = (a >> at) & 255, to = (b >> at) & 255;
		return Std.int(from + (to - from) * t + 0.5) << at;
	}

	/** A tile like the icon of an app: its color from light to dark, and light on its upper edge. */
	public static function gel(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, light:Int, dark:Int) {
		box(g, x, y + 1.2, w, h, r, 0x000000, 0.22);
		blend(g, x, y, w, h, r, light, 1, dark, 1, true);
		rim(g, x, y, w, h, r, 1, 0.62, 0.12, 0.20);
	}

	/** The colors of a picture on a tile: white, and less of it for its depth. */
	public static function tones(dark:Int):Array<Int> {
		return [0xFFFFFF, mix(0xFFFFFF, dark, 0.13), mix(0xFFFFFF, dark, 0.32), mix(0xFFFFFF, dark, 0.56), mix(dark, 0x000000, 0.28), mix(dark, 0x000000, 0.62)];
	}

	/** Clear glass: the game shows through, tinted pink and blue, with light from above on its edge. */
	public static function glass(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		for (i in 0...6) box(g, x - 2.5 * i - 1, y - 1.5 * i + 3, w + 5 * i + 2, h + 4.5 * i + 2, r + 2.5 * i, 0x000000, 0.035);
		box(g, x, y, w, h, r, 0x16171D, 0.70);
		tint(g, x, y, w, h, r);
		pour(g, x, y, w, h, [0xFFFFFF, 0xFFFFFF, 0xFFFFFF], [0.10, 0.035, 0.02], [0, 60, 255], true);
		shape(g, x, y, w, h, r);
		edge(g, x - 1, y - 1, w + 2, h + 2, r + 1, 1.2, 0x000000, 0.38);
		rim(g, x + 1, y + 1, w - 2, h - 2, r - 1, 5, 0.10, 0.02, 0.04);
		rim(g, x, y, w, h, r, 1.3, 0.72, 0.16, 0.30);
	}

	/** A breath of pink at the upper left, of blue at the lower right. */
	static function tint(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		var m = new Matrix();
		m.createGradientBox(w, h, 0.95, x, y);
		g.beginGradientFill(GradientType.LINEAR, [PINK, PINK, BLUE, BLUE], [0.20, 0, 0, 0.18], [0, 112, 138, 255], m);
		shape(g, x, y, w, h, r);
	}

	/** The pane over the chosen thing: glass in the colors of the mod. */
	public static function lens(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		box(g, x - 1, y + 2, w + 2, h + 1, r + 1, 0x000000, 0.14);
		box(g, x, y, w, h, r, 0xFFFFFF, 0.12);
		dawn(g, x, y, w, h, r, 0.46, false);
		blend(g, x, y, w, h, r, 0xFFFFFF, 0.16, 0xFFFFFF, 0, true);
		rim(g, x, y, w, h, r, 1.2, 0.80, 0.22, 0.34);
	}

	/** The sign of something that is worn. */
	public static function badge(g:Graphics, cx:Float, cy:Float) {
		blend(g, cx - 8, cy - 8, 16, 16, 8, 0x8CFFC6, 1, 0x2FC98A, 1, true);
		g.beginFill(INK, 1);
		g.moveTo(cx - 4.4, cy + 0.2);
		g.lineTo(cx - 2.9, cy - 1.3);
		g.lineTo(cx - 1.0, cy + 0.6);
		g.lineTo(cx + 3.0, cy - 3.6);
		g.lineTo(cx + 4.5, cy - 2.1);
		g.lineTo(cx - 1.0, cy + 3.7);
		g.endFill();
	}
}
