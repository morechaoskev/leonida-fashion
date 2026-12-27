import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFormatAlign;
import Art;

/** The highlighted piece, at the lower right. */
class Card extends Sprite {
	static inline var W = 540.0;
	static inline var H = 254.0;
	static inline var IN = 24.0;
	/** Where the names start, right of the picture. */
	static inline var AT = 118.0;
	static inline var MOST_DOTS = 17;

	static var MODES = ["", "PREVIEW", "WEARING", "LOADING", "NOT FOR THIS BODY"];
	/** The families of colors, a letter each; see `TINTS` in designs.rs. */
	static inline var TINTS = "kwgnroyebupdsc";
	static var COLORS = [0x23212B, 0xF6F3EA, 0x8F93A3, 0x9A6B45, 0xE23B45, 0xFF8A2B, 0xFFD23F, 0x3FB56B, 0x3D7BF0, 0x9354E8, 0xFF7FC2, 0xE0B04A, 0xCBD3E2, 0x6F7C47];

	var chip:Shape;
	var state:TextField;
	var path:TextField;
	var tile:Stamp;
	var logo:TextField;
	var title_:TextField;
	var small:TextField;
	var style:TextField;
	var count:TextField;
	var looks:Shape;
	var icon:TextField;
	var verdict:TextField;
	var goal = 0.0;

	public function new() {
		super();
		dock(1920);
		y = 1040 - H;
		var s = new Shape();
		addChild(s);
		Paint.glass(s.graphics, 0, 0, W, H, 28);
		chip = new Shape();
		addChild(chip);
		tile = new Stamp();
		tile.x = IN;
		tile.y = 60;
		tile.scaleX = tile.scaleY = 76 / 36;
		addChild(tile);
		looks = new Shape();
		addChild(looks);
		texts();
		visible = false;
	}

	function texts() {
		state = Txt.caps(this, 11, TextFormatAlign.CENTER);
		path = Txt.text(this, 15, TextFormatAlign.RIGHT);
		logo = Txt.logo(this);
		title_ = Txt.strong(this, 25, TextFormatAlign.LEFT);
		small = Txt.strong(this, 20, TextFormatAlign.LEFT);
		style = Txt.text(this, 17, TextFormatAlign.LEFT);
		count = Txt.text(this, 14, TextFormatAlign.RIGHT);
		icon = Txt.icon(this, 18);
		verdict = Txt.lines(this, 15, 72);
	}

	public function dock(right:Float) {
		x = right - 44 - W;
	}

	/** See `Main.wf_card`. */
	public function show(title:String, where:String, styleName:String, at:Int, of:Int, fit:String, tone:Int, mode:Int) {
		goal = title == null || title == "" ? 0 : 1;
		if (goal == 0) return;
		var f = where.split("\t"), used = IN + stateChip(mode) + 14, picture = f.length > 1 ? f[1] : "", tints = f.length > 2 ? f[2] : "";
		Txt.fit(path, used, 20, W - IN - used, f[0], Paint.MUTED);
		tile.show(picture);
		named(title, styleName, picture);
		looks.graphics.clear();
		if (of > 1) colors(tints, at, of);
		count.visible = of > 1;
		said(fit, tone, of > 1 ? 186 : 158);
	}

	/** The name, under the brand's if it has one. */
	function named(title:String, styleName:String, picture:String) {
		var brand = picture.charAt(0) == "@", x = picture == "" ? IN : AT, w = W - IN - x;
		logo.visible = brand;
		if (brand) Brand.write(logo, picture, x + 1, 74, w, 0.92, Paint.TEXT);
		var y = brand ? 89.0 : 68.0;
		Txt.put(title_, x - 2, y, W, title, Paint.TEXT);
		var long = title_.textWidth > w;
		title_.visible = !long;
		title_.width = w + 4;
		small.visible = long;
		if (long) Txt.fit(small, x - 2, y + 3, w + 4, title, Paint.TEXT);
		Txt.fit(style, x - 1, y + 34, w, styleName, Paint.SOFT);
	}

	/** Says what the card is about; returns how wide that is. */
	function stateChip(mode:Int):Float {
		var g = chip.graphics;
		g.clear();
		state.visible = mode != 0;
		if (mode == 0) return 0;
		Txt.put(state, IN, 22, 240, MODES[mode], mode < 3 ? Paint.INK : (mode == 4 ? Paint.GOLD : Paint.SOFT));
		var w = state.textWidth + 28;
		state.width = w;
		if (mode == 1) Paint.holo(g, IN, 18, w, 26, 13, false);
		if (mode == 2) Paint.blend(g, IN, 18, w, 26, 13, 0x9CFFD0, 1, 0x38D094, 1, true);
		if (mode < 3) Paint.blend(g, IN + 3, 19.5, w - 6, 10, 5, 0xFFFFFF, 0.7, 0xFFFFFF, 0.15, true);
		if (mode > 2) Paint.edge(g, IN, 18, w, 26, 13, 1.5, mode == 4 ? Paint.GOLD : Paint.SOFT, 0.8);
		return w;
	}

	/** The colors it comes in, the current one with a ring; a bar if there are too many or none are known. */
	function colors(tints:String, at:Int, of:Int) {
		Txt.put(count, W - IN - 120, 153, 120, at + " of " + of, Paint.MUTED);
		if (of > MOST_DOTS || tints.length != of) return progress(at, of);
		for (i in 0...of) dot(looks.graphics, IN + 12 + i * 23, 163, TINTS.indexOf(tints.charAt(i)), i == at - 1);
	}

	static function dot(g:Graphics, x:Float, y:Float, tint:Int, on:Bool) {
		if (on) Paint.edge(g, x - 11.5, y - 11.5, 23, 23, 11.5, 2, 0xFFFFFF, 0.95);
		if (tint < 0) return Paint.edge(g, x - 7.5, y - 7.5, 15, 15, 7.5, 1.5, Paint.MUTED, 0.9);
		Paint.blend(g, x - 7.5, y - 7.5, 15, 15, 7.5, Paint.mix(COLORS[tint], 0xFFFFFF, 0.22), 1, COLORS[tint], 1, true);
		Paint.edge(g, x - 7.5, y - 7.5, 15, 15, 7.5, 1, 0xFFFFFF, 0.35);
	}

	function progress(at:Int, of:Int) {
		var g = looks.graphics, w = W - 2 * IN - 90, part = Math.max(18, w / of);
		Paint.box(g, IN, 160, w, 6, 3, 0xFFFFFF, 0.12);
		Paint.holo(g, IN + (w - part) * (at - 1) / (of - 1), 160, part, 6, 3, false);
	}

	/** How it goes with the rest; `tone` 1: well, 2: maybe not, else just so. */
	function said(fit:String, tone:Int, y:Float) {
		var has = fit != null && fit != "";
		icon.visible = verdict.visible = has;
		if (!has) return;
		var color = tone == 1 ? Paint.MINT : (tone == 2 ? Paint.GOLD : Paint.SOFT);
		Txt.put(icon, IN - 5, y + 0.5, 30, tone == 1 ? "o" : (tone == 2 ? "f" : "g"), color);
		Txt.put(verdict, IN + 27, y, W - 2 * IN - 24, fit, color);
	}

	public function step() {
		var d = goal - alpha;
		alpha = Math.abs(d) < 0.04 ? goal : alpha + d * 0.3;
		visible = alpha > 0.02;
	}
}

/** What the camera shows, at the upper right: like the screen of a camcorder. */
class View extends Sprite {
	static inline var W = 420.0;
	static inline var H = 124.0;

	var heading:TextField;
	var hint:TextField;
	var lamp:Shape;
	var tick = 0;

	public function new() {
		super();
		dock(1920);
		y = 40;
		var s = new Shape();
		addChild(s);
		Paint.glass(s.graphics, 0, 0, W, H, 26);
		for (i in 0...4) corner(s.graphics, i % 2 == 0 ? 14 : W - 14, i < 2 ? 14 : H - 12, i % 2 == 0 ? 1 : -1, i < 2 ? 1 : -1);
		var tile = new Stamp();
		tile.x = 26;
		tile.y = 22;
		addChild(tile);
		tile.show("camcorder:0");
		heading = Txt.strong(this, 18, TextFormatAlign.LEFT);
		hint = Txt.lines(this, 14, 48);
		var on = Txt.caps(this, 10, TextFormatAlign.RIGHT);
		Txt.put(on, W - 92, 32, 50, "LIVE", 0xFF8FA6);
		lamp = new Shape();
		addChild(lamp);
		Paint.dot(lamp.graphics, W - 32, 40, 5, 0xFF4D6D);
		visible = false;
	}

	static function corner(g:Graphics, x:Float, y:Float, right:Float, down:Float) {
		g.beginFill(0xFFFFFF, 0.55);
		g.moveTo(x, y);
		g.lineTo(x + 16 * right, y);
		g.lineTo(x + 16 * right, y + 2 * down);
		g.lineTo(x + 2 * right, y + 2 * down);
		g.lineTo(x + 2 * right, y + 16 * down);
		g.lineTo(x, y + 16 * down);
		g.endFill();
	}

	public function dock(right:Float) {
		x = right - 44 - W;
	}

	public function show(what:String, how:String) {
		visible = what != null && what != "";
		if (!visible) return;
		Txt.fit(heading, 72, 27, W - 172, what, Paint.TEXT);
		Txt.put(hint, 26, 63, W - 44, how, Paint.MUTED);
	}

	public function step() {
		tick = (tick + 1) % 60;
		lamp.alpha = tick < 40 ? 1 : 0.25;
	}
}
