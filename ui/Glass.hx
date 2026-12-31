import flash.display.BitmapData;

@:bitmap("glass/shade0.png")
class Glass_shade0 extends BitmapData {}

@:bitmap("glass/tint0.png")
class Glass_tint0 extends BitmapData {}

@:bitmap("glass/light0.png")
class Glass_light0 extends BitmapData {}

@:bitmap("glass/shade1.png")
class Glass_shade1 extends BitmapData {}

@:bitmap("glass/tint1.png")
class Glass_tint1 extends BitmapData {}

@:bitmap("glass/light1.png")
class Glass_light1 extends BitmapData {}

@:bitmap("glass/shade2.png")
class Glass_shade2 extends BitmapData {}

@:bitmap("glass/tint2.png")
class Glass_tint2 extends BitmapData {}

@:bitmap("glass/light2.png")
class Glass_light2 extends BitmapData {}

@:bitmap("glass/shade3.png")
class Glass_shade3 extends BitmapData {}

@:bitmap("glass/tint3.png")
class Glass_tint3 extends BitmapData {}

@:bitmap("glass/light3.png")
class Glass_light3 extends BitmapData {}

@:bitmap("glass/shade4.png")
class Glass_shade4 extends BitmapData {}

@:bitmap("glass/tint4.png")
class Glass_tint4 extends BitmapData {}

@:bitmap("glass/light4.png")
class Glass_light4 extends BitmapData {}

@:bitmap("glass/shade5.png")
class Glass_shade5 extends BitmapData {}

@:bitmap("glass/tint5.png")
class Glass_tint5 extends BitmapData {}

@:bitmap("glass/light5.png")
class Glass_light5 extends BitmapData {}

@:bitmap("glass/shade6.png")
class Glass_shade6 extends BitmapData {}

@:bitmap("glass/tint6.png")
class Glass_tint6 extends BitmapData {}

@:bitmap("glass/light6.png")
class Glass_light6 extends BitmapData {}

@:bitmap("glass/shade7.png")
class Glass_shade7 extends BitmapData {}

@:bitmap("glass/tint7.png")
class Glass_tint7 extends BitmapData {}

@:bitmap("glass/light7.png")
class Glass_light7 extends BitmapData {}

@:bitmap("glass/shade8.png")
class Glass_shade8 extends BitmapData {}

@:bitmap("glass/tint8.png")
class Glass_tint8 extends BitmapData {}

@:bitmap("glass/light8.png")
class Glass_light8 extends BitmapData {}

@:bitmap("glass/shade9.png")
class Glass_shade9 extends BitmapData {}

@:bitmap("glass/tint9.png")
class Glass_tint9 extends BitmapData {}

@:bitmap("glass/light9.png")
class Glass_light9 extends BitmapData {}

@:bitmap("glass/shade10.png")
class Glass_shade10 extends BitmapData {}

@:bitmap("glass/tint10.png")
class Glass_tint10 extends BitmapData {}

@:bitmap("glass/light10.png")
class Glass_light10 extends BitmapData {}

@:bitmap("glass/shade11.png")
class Glass_shade11 extends BitmapData {}

@:bitmap("glass/tint11.png")
class Glass_tint11 extends BitmapData {}

@:bitmap("glass/light11.png")
class Glass_light11 extends BitmapData {}

@:bitmap("glass/shade12.png")
class Glass_shade12 extends BitmapData {}

@:bitmap("glass/tint12.png")
class Glass_tint12 extends BitmapData {}

@:bitmap("glass/light12.png")
class Glass_light12 extends BitmapData {}

@:bitmap("glass/shade13.png")
class Glass_shade13 extends BitmapData {}

@:bitmap("glass/tint13.png")
class Glass_tint13 extends BitmapData {}

@:bitmap("glass/light13.png")
class Glass_light13 extends BitmapData {}

@:bitmap("glass/tileshade.png")
class Glass_tileshade extends BitmapData {}

@:bitmap("glass/tilelight.png")
class Glass_tilelight extends BitmapData {}

@:bitmap("glass/pink.png")
class Glass_pink extends BitmapData {}

@:bitmap("glass/violet.png")
class Glass_violet extends BitmapData {}

@:bitmap("glass/blue.png")
class Glass_blue extends BitmapData {}

@:bitmap("glass/white.png")
class Glass_white extends BitmapData {}

@:bitmap("glass/black.png")
class Glass_black extends BitmapData {}

/** Written by make_glass.py: the pictures, and where the letters of the name are. */
class Glass {
	/** Pixels of a unit in the letters. */
	public static inline var DENSE = 2.4;
	public static inline var LETTERS = 14;
	/** From the upper side of a tall letter to the line that they stand on. */
	public static inline var HIGH = 49.07;
	public static inline var WIDE = 556.0;
	/** How much larger the pictures are than what is on them, on every side. */
	public static inline var PAD = 8;
	public static inline var TILE = 100;
	/** The upper left corner of every letter's pictures. */
	public static var SPOTS:Array<Float> = [-8.00, -7.41, 33.58, 6.34, 72.76, 6.34, 115.57, 6.34, 158.52, -10.88, 179.38, -7.96, 223.29, 6.34, 284.42, -7.27, 325.31, 6.34, 365.65, 6.34, 400.58, -7.96, 443.53, -10.88, 464.39, 6.34, 507.20, 6.34];
	static var made:Dynamic = {};

	/** A picture by its name. Each is only made once. */
	public static function get(name:String):BitmapData {
		var d:BitmapData = Reflect.field(made, name);
		if (d == null) {
			d = find(name);
			Reflect.setField(made, name, d);
		}
		return d;
	}

	static function find(name:String):BitmapData {
		return switch (name) {
			case "shade0": new Glass_shade0(0, 0);
			case "tint0": new Glass_tint0(0, 0);
			case "light0": new Glass_light0(0, 0);
			case "shade1": new Glass_shade1(0, 0);
			case "tint1": new Glass_tint1(0, 0);
			case "light1": new Glass_light1(0, 0);
			case "shade2": new Glass_shade2(0, 0);
			case "tint2": new Glass_tint2(0, 0);
			case "light2": new Glass_light2(0, 0);
			case "shade3": new Glass_shade3(0, 0);
			case "tint3": new Glass_tint3(0, 0);
			case "light3": new Glass_light3(0, 0);
			case "shade4": new Glass_shade4(0, 0);
			case "tint4": new Glass_tint4(0, 0);
			case "light4": new Glass_light4(0, 0);
			case "shade5": new Glass_shade5(0, 0);
			case "tint5": new Glass_tint5(0, 0);
			case "light5": new Glass_light5(0, 0);
			case "shade6": new Glass_shade6(0, 0);
			case "tint6": new Glass_tint6(0, 0);
			case "light6": new Glass_light6(0, 0);
			case "shade7": new Glass_shade7(0, 0);
			case "tint7": new Glass_tint7(0, 0);
			case "light7": new Glass_light7(0, 0);
			case "shade8": new Glass_shade8(0, 0);
			case "tint8": new Glass_tint8(0, 0);
			case "light8": new Glass_light8(0, 0);
			case "shade9": new Glass_shade9(0, 0);
			case "tint9": new Glass_tint9(0, 0);
			case "light9": new Glass_light9(0, 0);
			case "shade10": new Glass_shade10(0, 0);
			case "tint10": new Glass_tint10(0, 0);
			case "light10": new Glass_light10(0, 0);
			case "shade11": new Glass_shade11(0, 0);
			case "tint11": new Glass_tint11(0, 0);
			case "light11": new Glass_light11(0, 0);
			case "shade12": new Glass_shade12(0, 0);
			case "tint12": new Glass_tint12(0, 0);
			case "light12": new Glass_light12(0, 0);
			case "shade13": new Glass_shade13(0, 0);
			case "tint13": new Glass_tint13(0, 0);
			case "light13": new Glass_light13(0, 0);
			case "tileshade": new Glass_tileshade(0, 0);
			case "tilelight": new Glass_tilelight(0, 0);
			case "pink": new Glass_pink(0, 0);
			case "violet": new Glass_violet(0, 0);
			case "blue": new Glass_blue(0, 0);
			case "white": new Glass_white(0, 0);
			default: new Glass_black(0, 0);
		}
	}
}
