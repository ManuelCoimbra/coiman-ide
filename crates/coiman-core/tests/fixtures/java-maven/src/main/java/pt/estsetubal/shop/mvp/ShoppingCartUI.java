package pt.estsetubal.shop.mvp;

import javafx.scene.layout.BorderPane;
import pt.estsetubal.shop.observer.Observer;

public class ShoppingCartUI extends BorderPane implements Observer {
    @Override
    public void update(Object arg) {
        // TODO: show the total
    }

    public void setTriggers(ShoppingCartPresenter presenter) {
        // unfinished exercise: this doesn't compile yet
        presenter.
    }
}
