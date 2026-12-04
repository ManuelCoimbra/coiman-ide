package pt.estsetubal.shop.model;

import java.util.ArrayList;
import java.util.List;
import pt.estsetubal.shop.observer.Subject;

public class ShoppingCart extends Subject {
    private final List<Product> products = new ArrayList<>();

    public void addProduct(Product p) {
        products.add(p);
        // TODO: notify the observers
    }

    public double getTotal() {
        // TODO: sum the prices
        return 0;
    }
}
