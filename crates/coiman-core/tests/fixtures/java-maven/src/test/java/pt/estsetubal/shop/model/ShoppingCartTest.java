package pt.estsetubal.shop.model;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class ShoppingCartTest {
    @Test
    void totalOfTwo() {
        ShoppingCart cart = new ShoppingCart();
        cart.addProduct(new Product("Pen", 1.5));
        cart.addProduct(new Product("Book", 12.0));
        assertEquals(13.5, cart.getTotal(), 0.001);
    }
}
