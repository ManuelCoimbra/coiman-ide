package pt.estsetubal.shop.model;

import java.util.List;

public class ProductListFactory {
    public static List<Product> create() {
        return List.of(new Product("Pen", 1.5), new Product("Book", 12.0));
    }
}
