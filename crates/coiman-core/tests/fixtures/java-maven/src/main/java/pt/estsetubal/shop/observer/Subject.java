package pt.estsetubal.shop.observer;

import java.util.ArrayList;
import java.util.List;

public abstract class Subject {
    private final List<Observer> observers = new ArrayList<>();

    public void addObserver(Observer o) {
        observers.add(o);
    }

    protected void notifyObservers(Object arg) {
        for (Observer o : observers) {
            o.update(arg);
        }
    }
}
