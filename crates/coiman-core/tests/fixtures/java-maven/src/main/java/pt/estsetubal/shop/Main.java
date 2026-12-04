package pt.estsetubal.shop;

import javafx.application.Application;
import javafx.scene.Scene;
import javafx.stage.Stage;
import pt.estsetubal.shop.model.ShoppingCart;
import pt.estsetubal.shop.mvp.ShoppingCartPresenter;
import pt.estsetubal.shop.mvp.ShoppingCartUI;

public class Main extends Application {
    @Override
    public void start(Stage stage) {
        ShoppingCart model = new ShoppingCart();
        ShoppingCartUI view = new ShoppingCartUI();
        new ShoppingCartPresenter(model, view);
        stage.setScene(new Scene(view, 640, 480));
        stage.show();
    }

    public static void main(String[] args) {
        launch(args);
    }
}
