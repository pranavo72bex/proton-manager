import "../components/component.css";

function ListTile({ leading, trailing }) {
    return (
        <div className="list-tile">
            <span className="list-tile-content">{leading}</span>
            <button className="list-trailing">{trailing}</button>
        </div>
    )
}

export default ListTile;