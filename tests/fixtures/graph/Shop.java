package a;
import java.util.*;
class Shop {
  private Cart cart;
  void a(Map<String, String> m) { m.store("k", "v"); }
  void b() { cart.store("x"); }
  void c() { var v = cart; v.store("y"); }
  void d() { try (Cart r = new Cart()) { r.store("z"); } catch (Exception e) { e.printStackTrace(); } }
}
