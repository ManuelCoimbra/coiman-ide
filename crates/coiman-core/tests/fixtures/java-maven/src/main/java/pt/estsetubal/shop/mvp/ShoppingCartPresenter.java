package pt.estsetubal.shop.mvp;

import pt.estsetubal.shop.model.Product;
import pt.estsetubal.shop.model.ShoppingCart;

public class ShoppingCartPresenter {
    private final ShoppingCart model;
    private final ShoppingCartUI view;

    public ShoppingCartPresenter(ShoppingCart model, ShoppingCartUI view) {
        this.model = model;
        this.view = view;
        model.addObserver(view);
    }

    public void doAddProduct(Product p) {
        model.addProduct(p);
    }
}
