import "../components/component.css";

function ListTile({ leading, trailing }) {
    return (
        <div className="list-tile">
            <span className="list-tile-content">{leading}</span>
            <button className="trailing">{trailing}</button>
        </div>
    )
}

export default ListTile;