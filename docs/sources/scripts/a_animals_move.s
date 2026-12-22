module a_animals_move;

void main(long hU, long dstX, long dstY)
{
  CUnit       *pU;
  long        res;
  TSL3DPoint  pt;
  
  pU = HMO(hU);
  if (!pU)
    return;
    
  pt.x = dstX;
  pt.y = dstY;

  unit::MoveToPt(pU, &pt, 0);

  pU = HMO(hU);
  if (!pU)
    return;

  //Dissappear!
  DestroyMapObj(pU);
};