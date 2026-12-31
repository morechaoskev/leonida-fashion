import flash.display.Bitmap;
import flash.display.GradientType;
import flash.display.Shape;
import flash.display.Sprite;
import flash.geom.Matrix;
import Art;
import Glass;

/**
 * The name of the mod in letters of liquid glass. When the menu opens the emblem springs up and the letters come up
 * one after another like bubbles; now and then light runs along them. Everything is a picture or drawn once: what
 * moves is only shown, faded, moved and made larger.
 */
class Title extends Sprite {
	/** When what happens, in frames. */
	static inline var RISE = 5;
	static inline var EACH = 1.5;
	static inline var LONG = 17;
	static inline var LIGHT = 52;
	static inline var AGAIN = 330;
	/** From one word to the other. */
	static inline var BETWEEN = 12.0;

	var emblem:Emblem;
	var letters:Array<Sprite> = [];
	var gleam:Array<Bitmap> = [];
	/** The line each of them stands on. */
	var feet:Array<Float> = [];
	var size = 1.0;
	var clock = 0;

	public function new() {
		super();
		// Its two words are equally long and stand below each other, with the emblem on their left.
		var tile = Fit.emblem, half = Glass.LETTERS >> 1, second = Glass.SPOTS[2 * half] - Glass.SPOTS[0];
		var words = Glass.WIDE - second;
		size = (tile - BETWEEN) / 2 / Glass.HIGH;
		var left = (Fit.row - tile - 20 - words * size) / 2;
		emblem = new Emblem(tile / Glass.TILE);
		emblem.x = left + tile / 2;
		emblem.y = tile / 2;
		addChild(emblem);
		left += tile + 20;
		for (i in 0...Glass.LETTERS) if (i < half) letter(i, left, Glass.HIGH * size) else letter(i, left - second * size, tile);
	}

	/** A letter, held at the middle of its foot. */
	function letter(i:Int, left:Float, foot:Float) {
		var s = new Sprite(), shade = Glass.get("shade" + i);
		var wide = shade.width / Glass.DENSE;
		s.x = left + (Glass.SPOTS[2 * i] + wide / 2) * size;
		s.y = foot;
		feet.push(foot);
		addChild(s);
		layer(s, "shade" + i, i, wide, 1);
		if (!Paint.clear) layer(s, "tint" + i, i, wide, 0.80);
		layer(s, "light" + i, i, wide, 1);
		gleam.push(layer(s, "light" + i, i, wide, 0));
		letters.push(s);
	}

	static function layer(on:Sprite, name:String, i:Int, wide:Float, much:Float):Bitmap {
		var b = new Bitmap(Glass.get(name));
		b.smoothing = true;
		b.scaleX = b.scaleY = 1 / Glass.DENSE;
		b.x = -wide / 2;
		b.y = Glass.SPOTS[2 * i + 1] - Glass.HIGH;
		b.alpha = much;
		on.addChild(b);
		return b;
	}

	/** Everything from the beginning. */
	public function begin() {
		clock = 0;
		for (b in gleam) b.alpha = 0;
		step();
	}

	public function step() {
		clock++;
		if (clock >= LIGHT + AGAIN) clock = LIGHT;
		emblem.step(clock);
		if (clock <= RISE + EACH * letters.length + LONG + 1) for (i in 0...letters.length) rise(letters[i], feet[i], (clock - RISE - i * EACH) / LONG);
		if (clock >= LIGHT && clock < LIGHT + 46) shine((clock - LIGHT) / 45);
	}

	/** A letter `t` (0 to 1) of the way up. It goes a little too far, and comes back. */
	function rise(s:Sprite, foot:Float, t:Float) {
		if (t < 0) t = 0;
		if (t > 1) t = 1;
		var rest = Math.exp(-5.2 * t) * Math.cos(7.2 * t) * (1 - t);
		s.alpha = Math.min(1, t * 3.4);
		s.y = foot + 22 * rest;
		s.scaleX = size * (1 - 0.34 * rest);
		s.scaleY = size * (1 - 0.52 * rest);
	}

	/** Light on the letters, `t` (0 to 1) of the way along them. */
	function shine(t:Float) {
		var at = t * (gleam.length + 7) - 3.5;
		for (i in 0...gleam.length) {
			var a = 1 - Math.abs(i - at) / 3.2;
			gleam[i].alpha = a > 0 && t < 1 ? a * a * (3 - 2 * a) * 0.95 : 0;
		}
	}
}

/** A hanger on a tile of glass like the icon of an app. It swings on its hook. */
class Emblem extends Sprite {
	var hanger:Shape;
	var size:Float;

	public function new(size:Float) {
		super();
		this.size = size;
		var h = Glass.TILE / 2;
		picture("tileshade", h);
		if (!Paint.clear) {
			var s = new Shape(), m = new Matrix();
			m.createGradientBox(2 * h, 2 * h, 0.7854, -h, -h);
			s.graphics.beginGradientFill(GradientType.LINEAR, [0xFF4FA4, 0x8E57FF, 0x2F97FF], [0.92, 0.90, 0.92], [24, 128, 232], m);
			Paint.shape(s.graphics, -h, -h, 2 * h, 2 * h, 19);
			addChild(s);
		}
		picture("tilelight", h);
		hanger = new Shape();
		hanger.y = -24;
		addChild(hanger);
		Art.draw(hanger.graphics, "emblem", -29, -6, 58, [0xFFFFFF, Paint.clear ? 0xF4F4F8 : 0xF3ECFF, 0, 0, 0, Paint.clear ? 0x15161C : 0x2A0F55]);
	}

	function picture(name:String, h:Float) {
		var b = new Bitmap(Glass.get(name));
		b.smoothing = true;
		b.scaleX = b.scaleY = 1 / Glass.DENSE;
		b.x = b.y = -h - Glass.PAD;
		addChild(b);
	}

	/** `clock`: frames since the menu opened. */
	public function step(clock:Int) {
		var t = Math.min(1, clock / 14), away = (1 - t) * (1 - t);
		scaleX = scaleY = size * (t >= 1 ? 1 : 1 - away * 0.55 + Math.sin(t * 3.1416) * 0.10);
		alpha = Math.min(1, clock / 5);
		// It hangs still in the end; when light runs over the name it moves a little.
		var wide = clock < 52 ? 26.0 * Math.exp(-clock * 0.055) : 7.0 * Math.exp(-(clock - 52) * 0.045);
		var turn = clock < 52 ? clock * 0.27 : (clock - 52) * 0.21 + 1.5708;
		hanger.rotation = wide < 0.15 ? 0 : wide * Math.cos(turn);
	}
}
