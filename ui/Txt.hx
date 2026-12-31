import flash.display.Sprite;
import flash.text.Font;
import flash.text.TextField;
import flash.text.TextFormat;
import flash.text.TextFormatAlign;

@:font("Text.ttf", " -~ -ſ–-—‘-„•…‹-›Ơ-ưȘ-ț΄-ώЀ-џҐ-ґẠ-ỹ←-↓")
class TextFont extends Font {}

@:font("Bold.ttf", " -~ -ſ–-—‘-„•…‹-›Ơ-ưȘ-ț΄-ώЀ-џҐ-ґẠ-ỹ←-↓")
class BoldFont extends Font {}

@:font("Icons.ttf", "a-z")
class IconFont extends Font {}

/** The same letters a little fatter: what a shadow under them looks like. */
@:font("TextShade.ttf", " -~ -ſ–-—‘-„•…‹-›Ơ-ưȘ-ț΄-ώЀ-џҐ-ґẠ-ỹ←-↓")
class TextShade extends Font {}

@:font("BoldShade.ttf", " -~ -ſ–-—‘-„•…‹-›Ơ-ưȘ-ț΄-ώЀ-џҐ-ґẠ-ỹ←-↓")
class BoldShade extends Font {}

/** A piece of text with a soft shadow, so that it can be read on whatever the game shows behind the glass. */
class Word extends Sprite {
	/** Above 0 for a shadow, and how dark the wide part of it is. */
	public static var shade = 0.0;
	public static var wide = 0.0;

	public var text(default, set):String;
	public var textColor(default, set):Int;
	/** How wide the field is: text is cut off there, or goes on in the next line. */
	public var room(default, set):Float;
	public var textWidth(get, never):Float;

	var face:TextField;
	var fat:TextField;
	var under:TextField;

	/** `other`: the font of the shadow. */
	public function new(font:String, other:String, size:Float, align:TextFormatAlign) {
		super();
		if (shade > 0) {
			fat = field(other, size, align, 0x000000);
			fat.alpha = wide;
			under = field(font, size, align, 0x000000);
			under.y = 1.1;
			under.alpha = shade;
			// Letters without a fatter font of their own: their shadow comes out on both sides instead.
			if (font == other) {
				fat.x = fat.y = 0.9;
				under.x = -0.9;
			}
		}
		face = field(font, size, align, Paint.TEXT);
	}

	function field(font:String, size:Float, align:TextFormatAlign, color:Int):TextField {
		var t = new TextField();
		t.embedFonts = true;
		t.selectable = false;
		t.defaultTextFormat = new TextFormat(font, size, color, null, null, null, null, null, align);
		t.height = size * 1.7;
		addChild(t);
		return t;
	}

	/** Lets it go on for several lines. */
	public function long(height:Float) {
		for (t in [fat, under, face]) if (t != null) {
			t.multiline = true;
			t.wordWrap = true;
			t.height = height;
		}
	}

	function set_text(s:String):String {
		if (fat != null) fat.text = under.text = s;
		face.text = s;
		return text = s;
	}

	function set_textColor(color:Int):Int {
		face.textColor = color;
		return textColor = color;
	}

	function set_room(w:Float):Float {
		if (fat != null) fat.width = under.width = w;
		face.width = w;
		return room = w;
	}

	function get_textWidth():Float {
		return face.textWidth;
	}
}

/** Text. */
class Txt {
	/** The size brands' names are written in. */
	public static inline var LOGO = 30;

	static var medium:String;
	static var bold:String;
	static var icons:String;
	static var brands:String;
	static var mediumShade:String;
	static var boldShade:String;

	public static function register() {
		Font.registerFont(TextFont);
		Font.registerFont(BoldFont);
		Font.registerFont(IconFont);
		Font.registerFont(BrandData.BrandFont);
		Font.registerFont(TextShade);
		Font.registerFont(BoldShade);
		medium = new TextFont().fontName;
		bold = new BoldFont().fontName;
		icons = new IconFont().fontName;
		brands = new BrandData.BrandFont().fontName;
		mediumShade = new TextShade().fontName;
		boldShade = new BoldShade().fontName;
	}

	static function make(parent:Sprite, font:String, other:String, size:Float, align:TextFormatAlign):Word {
		var t = new Word(font, other, size, align);
		parent.addChild(t);
		return t;
	}

	/** On clear glass, small text is as fat as the names of the apps on a home screen. */
	public static function text(p:Sprite, size:Int, align:TextFormatAlign):Word {
		return Paint.clear && size < 18 ? strong(p, size, align) : make(p, medium, mediumShade, size, align);
	}

	public static function strong(p:Sprite, size:Int, align:TextFormatAlign):Word {
		return make(p, bold, boldShade, size, align);
	}

	public static function icon(p:Sprite, size:Int):Word {
		return make(p, icons, icons, size, TextFormatAlign.CENTER);
	}

	/** How a brand writes itself; see `Brand.write`. */
	public static function logo(p:Sprite):Word {
		return make(p, brands, brands, LOGO, TextFormatAlign.LEFT);
	}

	/** Text that goes on for several lines. */
	public static function lines(p:Sprite, size:Int, height:Float):Word {
		var t = text(p, size, TextFormatAlign.LEFT);
		t.long(height);
		return t;
	}

	public static function put(t:Word, x:Float, y:Float, w:Float, s:String, color:Int) {
		t.x = x;
		t.y = y;
		t.room = w;
		t.text = s == null ? "" : s;
		t.textColor = color;
		t.visible = true;
	}

	/** The same, with "…" at the end of what is too long for one line. */
	public static function fit(t:Word, x:Float, y:Float, w:Float, s:String, color:Int) {
		put(t, x, y, w, s, color);
		if (s == null || t.textWidth <= w - 5) return;
		var n = Std.int(s.length * (w - 5) / t.textWidth) + 2;
		do {
			n--;
			t.text = StringTools.rtrim(s.substr(0, n)) + "\u2026";
		} while (n > 3 && t.textWidth > w - 5);
	}
}
