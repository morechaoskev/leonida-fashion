import flash.display.GradientType;
import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.geom.Matrix;
import Txt;

/**
 * Colors and shapes. Round corners are drawn as short straight lines: only `moveTo`, `lineTo` and
 * fills, which every movie of this game gets along with.
 */
class Paint {
	public static inline var TEXT = 0xFFFFFF;
	public static var SOFT = 0xE6E6EE;
	public static var MUTED = 0xB4B6C2;
	/** Text on something bright. */
	public static inline var INK = 0x0B0B12;
	public static var PINK = 0xFF5FB0;
	public static var VIOLET = 0xA57BFF;
	public static var BLUE = 0x45B6FF;
	public static var MINT = 0x6FF0AC;
	public static var GOLD = 0xFFD60A;

	/** Clear glass: no colors at all, and more of the game shows through. */
	public static var clear = false;
	/** How dark the glass is: 1 as it is meant, less for clearer glass, more for easier reading. */
	public static var deep = 1.0;

	/** Chooses the look, and how clear (-100) or dark (100) the glass is. What is drawn already doesn't change. */
	public static function wear(on:Bool, tint:Int) {
		clear = on;
		deep = tint < 0 ? 1 + tint / 160 : 1 + tint / 60;
		SOFT = on ? 0xFFFFFF : 0xE6E6EE;
		MUTED = on ? 0xF6F6FA : (Flow.on ? 0xD0D2DC : 0xB4B6C2);
		PINK = on ? 0xFFFFFF : 0xFF5FB0;
		VIOLET = on ? 0xFFFFFF : 0xA57BFF;
		BLUE = on ? 0xFFFFFF : 0x45B6FF;
		MINT = on ? 0xFFFFFF : 0x6FF0AC;
		GOLD = on ? 0xFFFFFF : 0xFFD60A;
		DAWN = [PINK, VIOLET, BLUE];
		Word.shade = on ? Math.min(0.88, 0.74 + Math.max(0, 1 - deep) * 0.36) : 0.30;
		Word.wide = on ? Word.shade * 0.86 : Word.shade * 0.62;
	}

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
		pour(g, x, y, w, h, DAWN, clear ? [1.0, 0.72, 1.0] : [1.0, 1.0, 1.0], THIRDS, false);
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
		if (clear) return drop(g, x, y, w, h, r);
		box(g, x, y + 1.2, w, h, r, 0x000000, 0.22);
		blend(g, x, y, w, h, r, light, 1, dark, 1, true);
		rim(g, x, y, w, h, r, 1, 0.62, 0.12, 0.20);
	}

	/** A small piece of clear glass. */
	public static function drop(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		box(g, x, y, w, h, r, SMOKE, 0.30);
		pour(g, x, y, w, h, [0xFFFFFF, 0xFFFFFF, 0xFFFFFF], [0.26, 0.08, 0.15], [0, 110, 255], true);
		shape(g, x, y, w, h, r);
		edges(g, x, y, w, h, r, 0.9, 1, 2, 0.22);
	}

	/** The colors of a picture on a tile: white, and less of it for its depth. */
	public static function tones(dark:Int):Array<Int> {
		if (clear) return [0xFFFFFF, 0xF3F3F7, 0xD9DAE2, 0xA9ABB8, 0x565863, 0x15161C];
		return [0xFFFFFF, mix(0xFFFFFF, dark, 0.13), mix(0xFFFFFF, dark, 0.32), mix(0xFFFFFF, dark, 0.56), mix(dark, 0x000000, 0.28), mix(dark, 0x000000, 0.62)];
	}

	/** A pane of glass, as dark as the writing on it needs. What is in it comes next, and then its `gloss`. */
	public static function glass(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		shadow(g, x, y, w, h, r);
		if (clear) {
			// The sky is mostly behind its upper part, so it is darker there; a small pane at the top is all in front of it.
			var small = h < 160;
			pour(g, x, y, w, h, [SMOKE, SMOKE, SMOKE], [much(small ? 0.46 : 0.34), much(small ? 0.45 : 0.25), much(small ? 0.42 : 0.17)], [0, 110, 255], true);
			shape(g, x, y, w, h, r);
		} else {
			pour(g, x, y, w, h, [0x15131D, 0x12121B, 0x10121B], [much(0.66), much(0.60), much(0.56)], [0, 110, 255], true);
			shape(g, x, y, w, h, r);
		}
	}

	/** `alpha` for glass as dark as it was chosen to be. */
	static function much(alpha:Float):Float {
		return Math.min(0.92, alpha * deep);
	}

	/** The groove that the tabs and the search lie in. */
	public static function tray(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		if (clear) box(g, x, y, w, h, r, SMOKE, much(0.13)) else box(g, x, y, w, h, r, 0xFFFFFF, 0.075);
		edges(g, x, y, w, h, r, 1, clear ? 0.42 : 0.26, 1, 0);
	}

	/** What the rows of the list lie on. */
	public static function sheet(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		if (clear) box(g, x, y, w, h, r, SMOKE, much(0.10)) else box(g, x, y, w, h, r, 0xFFFFFF, 0.055);
		edges(g, x, y, w, h, r, 1, clear ? 0.36 : 0.22, 1, 0);
	}

	/** The soft shadow around a pane. There is none under it: clear glass would show it. */
	static function shadow(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		for (i in 0...10) {
			var out = 1 + 0.36 * i * i, q = reach(w, h, r), far = q + out;
			g.beginFill(0x000000, clear ? 0.014 : 0.026);
			g.moveTo(x - out + far, y - out * 0.6 + 3);
			around(g, x - out, y - out * 0.6 + 3, w + 2 * out, h + out * 1.7, far);
			g.lineTo(x + q, y);
			back(g, x, y, w, h, q);
			g.lineTo(x - out + far, y - out * 0.6 + 3);
			g.endFill();
		}
	}

	/** How bright the lines of light at the upper and lower edge are, from the edge inwards. */
	static var FALL = [0.86, 0.36, 0.19, 0.09];

	/**
	 * The edge of a piece of glass, the way Apple lights it: a thin bright line above and below that fades on its way
	 * around the corners, softer ones inside of it, and a thin dark line around all of it that shows most on the sides.
	 * There are no colors in it. `much`: how much light there is; `lines`: how many of them, each `t` wide.
	 */
	public static function edges(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float, t:Float, much:Float, lines:Int, dark:Float) {
		var turn = Std.int(Math.min(112, Math.max(10, 330 * r / h)));
		if (dark > 0) {
			pour(g, x, y, w, h, [0, 0, 0, 0], [dark * 0.45, dark, dark, dark * 0.75], [0, turn, 255 - turn, 255], true);
			ring(g, x - t, y - t, w + 2 * t, h + 2 * t, r + t, t);
		}
		for (i in 0...lines) {
			var a = Math.min(1, FALL[i] * much), d = i * t;
			pour(g, x, y, w, h, [0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF, 0xFFFFFF], [a, a * 0.62, a * 0.17, a * 0.17, a * 0.56, a * 0.92], [0, Std.int(turn * 0.45), turn, 255 - turn, 255 - Std.int(turn * 0.45), 255], true);
			ring(g, x + d, y + d, w - 2 * d, h - 2 * d, r - d, t);
		}
	}

	/** Light on a pane: its edges, and a soft glow inside of them. */
	public static function gloss(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		for (i in 0...9) edge(g, x + i * 1.6, y + i * 1.6, w - i * 3.2, h - i * 3.2, r - i * 1.6, 1.6, 0xFFFFFF, (clear ? 0.062 : 0.050) * (1 - i / 9) * (1 - i / 9));
		edges(g, x, y, w, h, r, 1.1, clear ? 1.0 : 0.86, 4, clear ? 0.42 : 0.50);
	}

	/** What clear glass is darkened with. */
	public static inline var SMOKE = 0x0A0B0F;

	/** The pane over the chosen thing: a drop of clear glass, with light all along its edge. */
	public static function lens(g:Graphics, x:Float, y:Float, w:Float, h:Float, r:Float) {
		for (i in 0...3) edge(g, x - 1 - i, y + 0.6 - i * 0.6, w + 2 + 2 * i, h + 1.6 + 2.2 * i, r + 1 + i, 1, 0x000000, 0.12 - 0.035 * i);
		pour(g, x, y, w, h, [0xFFFFFF, 0xFFFFFF, 0xFFFFFF], clear ? [0.30, 0.17, 0.24] : [0.27, 0.17, 0.22], [0, 128, 255], true);
		shape(g, x, y, w, h, r);
		for (i in 0...4) edge(g, x + i * 1.4, y + i * 1.4, w - i * 2.8, h - i * 2.8, r - i * 1.4, 1.4, 0xFFFFFF, 0.085 * (1 - i / 4));
		edges(g, x, y, w, h, r, 1.0, 1.1, 3, 0);
	}

	/** The same on the corner of a large icon. */
	public static function sign(g:Graphics, cx:Float, cy:Float) {
		box(g, cx - 14, cy - 13, 28, 28, 14, 0x000000, 0.28);
		blend(g, cx - 14, cy - 14, 28, 28, 14, clear ? 0xFFFFFF : 0x6BF2A8, 1, clear ? 0xDFE0E8 : 0x1FB873, 1, true);
		edges(g, cx - 14, cy - 14, 28, 28, 14, 1, 0.7, 1, 0);
		g.beginFill(clear ? INK : 0xFFFFFF, 1);
		tick(g, cx + 0.2, cy + 0.6, 1.62);
	}

	/** The sign of something that is loading. */
	public static function ring2(g:Graphics, cx:Float, cy:Float) {
		box(g, cx - 14, cy - 14, 28, 28, 14, 0x1C1D25, 0.85);
		edge(g, cx - 9, cy - 9, 18, 18, 9, 3, MINT, 1);
	}

	/** A tick, `k` times as large as in a list. */
	static function tick(g:Graphics, cx:Float, cy:Float, k:Float) {
		g.moveTo(cx - 4.4 * k, cy + 0.2 * k);
		g.lineTo(cx - 2.9 * k, cy - 1.3 * k);
		g.lineTo(cx - 1.0 * k, cy + 0.6 * k);
		g.lineTo(cx + 3.0 * k, cy - 3.6 * k);
		g.lineTo(cx + 4.5 * k, cy - 2.1 * k);
		g.lineTo(cx - 1.0 * k, cy + 3.7 * k);
		g.endFill();
	}

	/** The sign of something that is worn. */
	public static function badge(g:Graphics, cx:Float, cy:Float) {
		blend(g, cx - 8, cy - 8, 16, 16, 8, clear ? 0xFFFFFF : 0x8CFFC6, 1, clear ? 0xDFE0E8 : 0x2FC98A, 1, true);
		g.beginFill(INK, 1);
		tick(g, cx, cy, 1);
	}
}
