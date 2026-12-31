import flash.display.Bitmap;
import flash.display.Shape;
import flash.display.Sprite;
import Glass;

/**
 * The light inside of a pane of glass: large soft clouds that move like the wax of a lava lamp. They rise and sink,
 * get long on their way and wide where they turn, and lie over each other when they meet. Where each one is only
 * depends on the time, and no two need the same time for their way, so it never starts again.
 *
 * A cloud is one soft picture. It ends within a circle, so however it is turned inside of its frame, the frame only
 * has to stay inside of the pane for all of it to stay there.
 */
class Flow extends Sprite {
	/** If there is any. */
	public static var on = true;
	/** Frames since the menu was made; the same for every pane, so that they belong together. */
	public static var clock = 0;

	/** The clouds: which picture, in clear glass, how much of it, and there. */
	static var LOOK = ["pink", "violet", "blue", "violet", "pink"];
	static var MUCH = [0.72, 0.74, 0.74, 0.56, 0.52];
	static var CLEAR = ["white", "black", "white", "black", "white"];
	static var CLEAR_MUCH = [0.24, 0.38, 0.22, 0.30, 0.16];
	/**
	 * For each of them, NUMBERS: the middle of its way from left to right and how far it goes (in parts of the pane),
	 * how wide and how high it is, how many seconds it takes sideways and up and down, and where on its way it starts.
	 */
	static var LAMP = [
		0.47, 0.04, 1.00, 0.88, 71, 46, 0.02,
		0.54, 0.04, 1.00, 0.92, 83, 54, 0.52,
		0.50, 0.05, 0.98, 0.84, 97, 40, 0.27,
		0.36, 0.05, 0.74, 0.62, 67, 36, 0.72,
		0.64, 0.05, 0.74, 0.60, 59, 33, 0.90];
	static inline var NUMBERS = 7;

	var w:Float;
	var h:Float;
	var late:Float;
	var frames:Array<Sprite> = [];
	var clouds:Array<Sprite> = [];
	/** How large a picture is. */
	var size = 1.0;

	/** `n`: which pane it is; each is elsewhere on its way. */
	public function new(w:Float, h:Float, r:Float, n:Int) {
		super();
		this.w = w;
		this.h = h;
		late = 40 + n * 1300;
		visible = on;
		if (!on) return;
		wash(r);
		for (i in 0...(n == 0 ? 5 : 3)) cloud(Paint.clear ? CLEAR[i] : LOOK[i], Paint.clear ? CLEAR_MUCH[i] : MUCH[i]);
		step();
	}

	/** A little of the colors everywhere: the clouds don't reach the edges. */
	function wash(r:Float) {
		if (Paint.clear) return;
		var s = new Shape();
		addChild(s);
		Paint.pour(s.graphics, 0, 0, w, h, [0xFF429E, 0x864EFF, 0x2294FF], [0.17, 0.15, 0.17], [0, 128, 255], h > w);
		Paint.shape(s.graphics, 0, 0, w, h, r);
	}

	function cloud(name:String, much:Float) {
		var frame = new Sprite(), turn = new Sprite(), b = new Bitmap(Glass.get(name));
		b.smoothing = true;
		size = b.width;
		b.x = b.y = -size / 2;
		turn.addChild(b);
		frame.addChild(turn);
		frame.alpha = much;
		addChild(frame);
		frames.push(frame);
		clouds.push(turn);
	}

	public function step() {
		if (!on) return;
		var t = (clock / 30 + late) * 6.283185;
		for (i in 0...frames.length) move(i, i * NUMBERS, t);
	}

	/** Puts a cloud where it is by now. */
	function move(i:Int, k:Int, t:Float) {
		var up = t / LAMP[k + 5] + LAMP[k + 6] * 6.283185, quick = Math.cos(up);
		// Long while it is on its way, flat where it turns.
		var long = 0.80 + 0.42 * quick * quick;
		var wide = LAMP[k + 2] * w / 2 * (1.10 - 0.24 * quick * quick) * (1 + 0.06 * Math.sin(t / 19 + i * 1.7));
		var high = LAMP[k + 3] * h / 2 * long * (1 + 0.06 * Math.sin(t / 23 + i * 2.9));
		var x = (LAMP[k] + LAMP[k + 1] * Math.sin(t / LAMP[k + 4] + i * 2.4)) * w;
		// It goes as far up and down as there is room, and stays there a little.
		var y = h / 2 - Math.sin(up + 0.18 * Math.sin(2 * up)) * h * 0.30;
		var f = frames[i];
		f.scaleX = 2 * near(wide, Math.min(x, w - x)) / size;
		f.scaleY = 2 * near(high, Math.min(y, h - y)) / size;
		f.x = x;
		f.y = y;
		clouds[i].rotation = (t * (i % 2 == 0 ? 1 : -1) / (61 + 7 * i)) * 57.29578 % 360;
	}

	/** `a`, or softly less than that if there is only `room` for less. */
	static function near(a:Float, room:Float):Float {
		var d = a - room, soft = room * 0.30;
		if (d <= -soft) return a;
		return d >= soft ? room : a - (d + soft) * (d + soft) / (4 * soft);
	}
}
