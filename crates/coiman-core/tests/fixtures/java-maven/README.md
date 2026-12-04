# Shop MVP

A shopping cart that follows Model-View-Presenter, with the Observer pattern between the
model and its views. The exercises are left unfinished on purpose.

## Architecture

```mermaid
classDiagram
    Subject <|.. ShoppingCart
    Observer <|.. ShoppingCartUI
    ShoppingCartPresenter --> ShoppingCart
    ShoppingCartPresenter --> ShoppingCartUI
```

## Exercises

- [ ] TODO: make `ShoppingCart` notify its observers when a product is added.
- [ ] TODO: show the total in `ShoppingCartUI`.

See [the model](src/main/java/pt/estsetubal/shop/model/ShoppingCart.java).
